//! Subpixel RGB (LCD) text rendering inside GTK4 for `scale == 1` monitors.
//!
//! GTK4 dropped LCD subpixel antialiasing globally (forcing `CAIRO_ANTIALIAS_GRAY`
//! in `PangoCairo`). On HiDPI / fractional-scale displays (e.g. 4K @ 1.5x) grayscale
//! AA is crisp, whereas on `1x` displays (e.g. QHD @ 1.0x) small 13px glyphs look
//! noticeably blocky.
//!
//! `BarLabel` wraps a standard `gtk4::Label` on `scale > 1` monitors (preserving
//! native `wp_fractional_scale_v1` scaling), and a `gtk4::DrawingArea` on `scale == 1`
//! monitors that rasterizes Pango text onto an opaque `CAIRO_FORMAT_RGB24` surface
//! with `CAIRO_ANTIALIAS_SUBPIXEL` + RGB subpixel order and blits those exact RGB
//! pixels 1:1 into GTK4.

use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib;
use gtk4::glib::translate::{FromGlibPtrFull, ToGlibPtr};
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::{Align, DrawingArea, Label, StateFlags, Widget};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[link(name = "pangocairo-1.0")]
extern "C" {
    fn pango_cairo_create_layout(cr: *mut cairo::ffi::cairo_t) -> *mut pango::ffi::PangoLayout;
    fn pango_cairo_context_set_font_options(
        context: *mut pango::ffi::PangoContext,
        options: *const cairo::ffi::cairo_font_options_t,
    );
    fn pango_cairo_update_layout(
        cr: *mut cairo::ffi::cairo_t,
        layout: *mut pango::ffi::PangoLayout,
    );
    fn pango_cairo_show_layout(
        cr: *mut cairo::ffi::cairo_t,
        layout: *mut pango::ffi::PangoLayout,
    );
}

#[derive(Debug, Clone, Copy)]
pub struct SubpixelTheme {
    pub bg: (f64, f64, f64),
    pub module_hover_bg: (f64, f64, f64),
    pub ws_hover_bg: (f64, f64, f64),
    pub clock_letter_spacing: i32,
}

impl Default for SubpixelTheme {
    fn default() -> Self {
        let bg = (0x0b as f64 / 255.0, 0x0b as f64 / 255.0, 0x0e as f64 / 255.0);
        let cyan = (79.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0);
        Self {
            bg,
            module_hover_bg: blend(bg, cyan, 0.05),
            ws_hover_bg: blend(bg, cyan, 0.06),
            clock_letter_spacing: 3,
        }
    }
}

impl SubpixelTheme {
    /// Extract `@bg0` and `.mod-clock` `letter-spacing` from the loaded stylesheet.
    pub fn from_css(css: &str) -> Self {
        let mut theme = Self::default();
        if let Some(bg) = parse_define_color_hex(css, "bg0") {
            theme.bg = bg;
            let cyan = parse_define_color_hex(css, "cyan")
                .unwrap_or((79.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0));
            theme.module_hover_bg = blend(bg, cyan, 0.05);
            theme.ws_hover_bg = blend(bg, cyan, 0.06);
        }
        if let Some(ls) = parse_clock_letter_spacing(css) {
            theme.clock_letter_spacing = ls;
        }
        theme
    }
}

fn blend(bg: (f64, f64, f64), fg: (f64, f64, f64), alpha: f64) -> (f64, f64, f64) {
    let inv = 1.0 - alpha;
    (
        bg.0 * inv + fg.0 * alpha,
        bg.1 * inv + fg.1 * alpha,
        bg.2 * inv + fg.2 * alpha,
    )
}

fn parse_define_color_hex(css: &str, name: &str) -> Option<(f64, f64, f64)> {
    for line in css.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("@define-color") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let key = parts.next()?;
        if key != name {
            continue;
        }
        let val = parts.next()?.trim_end_matches(';');
        if let Some(hex) = val.strip_prefix('#') {
            if hex.len() == 6 {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some((r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0));
            }
        }
    }
    None
}

fn parse_clock_letter_spacing(css: &str) -> Option<i32> {
    let idx = css.find(".mod-clock")?;
    let after = &css[idx..];
    let open = after.find('{')?;
    let close = after[open..].find('}')?;
    let block = &after[open + 1..open + close];
    for line in block.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("letter-spacing:") {
            let num = rest.trim().trim_end_matches(';').trim().trim_end_matches("px");
            if let Ok(v) = num.trim().parse::<f64>() {
                return Some(v.round() as i32);
            }
        }
    }
    None
}

/// True only on `1x` monitors where physical pixels match logical pixels 1:1.
pub fn monitor_uses_subpixel(monitor: Option<&gdk::Monitor>) -> bool {
    monitor.map(|m| m.scale_factor() == 1).unwrap_or(false)
}

pub fn subpixel_order_for_monitor(monitor: Option<&gdk::Monitor>) -> cairo::SubpixelOrder {
    use gdk::SubpixelLayout;
    match monitor.map(|m| m.subpixel_layout()) {
        Some(SubpixelLayout::HorizontalBgr) => cairo::SubpixelOrder::Bgr,
        Some(SubpixelLayout::VerticalRgb) => cairo::SubpixelOrder::Vrgb,
        Some(SubpixelLayout::VerticalBgr) => cairo::SubpixelOrder::Vbgr,
        _ => cairo::SubpixelOrder::Rgb,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverKind {
    None,
    Module,
    WorkspaceButton,
}

#[derive(Clone)]
pub enum BarLabel {
    Native(Label),
    Subpixel(SubpixelInner),
}

#[derive(Clone)]
pub struct SubpixelInner {
    area: DrawingArea,
    text: Rc<RefCell<String>>,
    theme: Rc<Cell<SubpixelTheme>>,
    order: cairo::SubpixelOrder,
    hover_kind: HoverKind,
    use_clock_spacing: bool,
    pending_resize: Rc<Cell<bool>>,
}

impl BarLabel {
    pub fn new(
        initial: Option<&str>,
        use_subpixel: bool,
        order: cairo::SubpixelOrder,
        theme: Rc<Cell<SubpixelTheme>>,
        hover_kind: HoverKind,
        use_clock_spacing: bool,
    ) -> Self {
        if !use_subpixel {
            return Self::Native(Label::new(initial));
        }

        let area = DrawingArea::new();
        let text = Rc::new(RefCell::new(initial.unwrap_or("").to_string()));
        let pending_resize = Rc::new(Cell::new(false));

        let inner = SubpixelInner {
            area: area.clone(),
            text: text.clone(),
            theme: theme.clone(),
            order,
            hover_kind,
            use_clock_spacing,
            pending_resize: pending_resize.clone(),
        };

        // Re-measure once realized so CSS font-family/size/weight are resolved.
        {
            let inner_r = inner.clone();
            area.connect_realize(move |_| {
                inner_r.update_size();
            });
        }
        // Redraw on hover/prelight or state changes.
        area.connect_state_flags_changed(|a, _| {
            a.queue_draw();
        });

        let draw_inner = inner.clone();
        area.set_draw_func(move |area, cr, w, h| {
            draw_inner.draw(area, cr, w, h);
        });

        inner.update_size();
        Self::Subpixel(inner)
    }

    pub fn widget(&self) -> &Widget {
        match self {
            Self::Native(l) => l.upcast_ref(),
            Self::Subpixel(s) => s.area.upcast_ref(),
        }
    }

    pub fn set_text(&self, text: &str) {
        match self {
            Self::Native(l) => l.set_text(text),
            Self::Subpixel(s) => {
                {
                    let mut cur = s.text.borrow_mut();
                    if cur.as_str() == text {
                        return;
                    }
                    cur.clear();
                    cur.push_str(text);
                }
                s.update_size();
                s.area.queue_draw();
            }
        }
    }

    pub fn add_css_class(&self, cls: &str) {
        self.widget().add_css_class(cls);
        if let Self::Subpixel(s) = self {
            s.update_size();
            s.area.queue_draw();
        }
    }

    pub fn remove_css_class(&self, cls: &str) {
        self.widget().remove_css_class(cls);
        if let Self::Subpixel(s) = self {
            s.update_size();
            s.area.queue_draw();
        }
    }

    pub fn set_visible(&self, visible: bool) {
        self.widget().set_visible(visible);
    }

    pub fn set_valign(&self, align: Align) {
        self.widget().set_valign(align);
    }

    pub fn set_single_line_mode(&self, single: bool) {
        if let Self::Native(l) = self {
            l.set_single_line_mode(single);
        }
    }

    pub fn set_tooltip_text(&self, tip: Option<&str>) {
        self.widget().set_tooltip_text(tip);
    }

    pub fn set_tooltip_markup(&self, tip: Option<&str>) {
        self.widget().set_tooltip_markup(tip);
    }

    pub fn add_controller(&self, controller: impl IsA<gtk4::EventController>) {
        self.widget().add_controller(controller);
    }

    pub fn refresh_style(&self) {
        if let Self::Subpixel(s) = self {
            s.update_size();
            s.area.queue_draw();
        }
    }
}

fn make_font_options(order: cairo::SubpixelOrder) -> Option<cairo::FontOptions> {
    let mut opts = cairo::FontOptions::new().ok()?;
    opts.set_antialias(cairo::Antialias::Subpixel);
    opts.set_subpixel_order(order);
    opts.set_hint_style(cairo::HintStyle::Slight);
    opts.set_hint_metrics(cairo::HintMetrics::On);
    Some(opts)
}

fn configure_layout(
    cr: &cairo::Context,
    area: &DrawingArea,
    text: &str,
    order: cairo::SubpixelOrder,
    letter_spacing_px: i32,
) -> pango::Layout {
    let layout = unsafe { pango::Layout::from_glib_full(pango_cairo_create_layout(cr.to_raw_none())) };

    if let Some(opts) = make_font_options(order) {
        let ctx = layout.context();
        unsafe {
            pango_cairo_context_set_font_options(ctx.to_glib_none().0, opts.to_glib_none().0);
        }
    }

    if let Some(fd) = area.pango_context().font_description() {
        layout.set_font_description(Some(&fd));
    }
    layout.set_single_paragraph_mode(true);

    if letter_spacing_px > 0 {
        let attrs = pango::AttrList::new();
        attrs.insert(pango::AttrInt::new_letter_spacing(
            letter_spacing_px * pango::SCALE,
        ));
        layout.set_attributes(Some(&attrs));
    }

    layout.set_text(text);
    unsafe {
        pango_cairo_update_layout(cr.to_raw_none(), layout.to_glib_none().0);
    }
    layout
}

fn measure_layout(layout: &pango::Layout) -> (i32, i32, i32, i32) {
    let (ink, log) = layout.pixel_extents();
    // 1px horizontal pad on each side keeps RGB subpixel edge fringes from clipping.
    let left_extra = (-ink.x()).max(0) + 1;
    let right_edge = log.width().max(ink.x() + ink.width()) + 1;
    let width = (left_extra + right_edge).max(1);
    let top_extra = (-ink.y()).max(0);
    let bottom_edge = log.height().max(ink.y() + ink.height());
    let height = (top_extra + bottom_edge).max(1);
    (width, height, left_extra, top_extra)
}

impl SubpixelInner {
    fn letter_spacing(&self) -> i32 {
        if self.use_clock_spacing {
            self.theme.get().clock_letter_spacing
        } else {
            0
        }
    }

    fn update_size(&self) {
        let text = self.text.borrow();
        if text.is_empty() {
            if self.area.content_width() != 0 || self.area.content_height() != 0 {
                self.area.set_content_width(0);
                self.area.set_content_height(0);
            }
            return;
        }
        let Ok(surf) = cairo::ImageSurface::create(cairo::Format::Rgb24, 1, 1) else {
            return;
        };
        let Ok(cr) = cairo::Context::new(&surf) else {
            return;
        };
        let layout = configure_layout(&cr, &self.area, &text, self.order, self.letter_spacing());
        let (w, h, _, _) = measure_layout(&layout);
        if self.area.content_width() != w {
            self.area.set_content_width(w);
        }
        if self.area.content_height() != h {
            self.area.set_content_height(h);
        }
    }

    fn resolve_bg(&self, area: &DrawingArea) -> (f64, f64, f64) {
        let theme = self.theme.get();
        let hovered = area.state_flags().contains(StateFlags::PRELIGHT);
        if !hovered {
            return theme.bg;
        }
        match self.hover_kind {
            HoverKind::None => theme.bg,
            HoverKind::Module => {
                if area.has_css_class("clickable") && !area.has_css_class("custom-brightness") {
                    theme.module_hover_bg
                } else {
                    theme.bg
                }
            }
            HoverKind::WorkspaceButton => theme.ws_hover_bg,
        }
    }

    fn draw(&self, area: &DrawingArea, cr: &cairo::Context, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let text = self.text.borrow();
        if text.is_empty() {
            return;
        }

        let Ok(surf) = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h) else {
            return;
        };
        let Ok(sub_cr) = cairo::Context::new(&surf) else {
            return;
        };

        let bg = self.resolve_bg(area);
        sub_cr.set_source_rgb(bg.0, bg.1, bg.2);
        let _ = sub_cr.paint();

        let layout = configure_layout(&sub_cr, area, &text, self.order, self.letter_spacing());
        let (req_w, req_h, left_pad, top_pad) = measure_layout(&layout);
        let (_, log) = layout.pixel_extents();

        // If CSS font resolved/changed since last measure, schedule an async resize.
        if (req_w != area.content_width() || req_h != area.content_height())
            && !self.pending_resize.replace(true)
        {
            let a = area.clone();
            let flag = self.pending_resize.clone();
            glib::idle_add_local_once(move || {
                flag.set(false);
                if a.content_width() != req_w {
                    a.set_content_width(req_w);
                }
                if a.content_height() != req_h {
                    a.set_content_height(req_h);
                }
                a.queue_draw();
            });
        }

        #[allow(deprecated)]
        let fg = area.style_context().color();
        sub_cr.set_source_rgba(
            fg.red() as f64,
            fg.green() as f64,
            fg.blue() as f64,
            fg.alpha() as f64,
        );

        let draw_x = left_pad as f64;
        let draw_y = ((h - log.height()) / 2).max(top_pad) as f64;
        sub_cr.move_to(draw_x, draw_y);
        unsafe {
            pango_cairo_show_layout(sub_cr.to_raw_none(), layout.to_glib_none().0);
        }

        drop(sub_cr);
        surf.flush();

        let _ = cr.set_source_surface(&surf, 0.0, 0.0);
        cr.set_operator(cairo::Operator::Source);
        let _ = cr.paint();
    }
}
