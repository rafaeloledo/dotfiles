//! GTK4 + layer-shell initialization, CSS installation, and zero-polling main-context dispatch.

use anyhow::{bail, Context, Result};
use gtk4::gdk;
use gtk4::glib;
use gtk4::CssProvider;
use std::env;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

static SET_GSK_RENDERER: AtomicBool = AtomicBool::new(false);
static SET_GSK_DEBUG: AtomicBool = AtomicBool::new(false);

/// Default to GTK4's Cairo 2D renderer when `GSK_RENDERER` is unset.
/// Avoids ~90+ MB of Vulkan/GL driver mappings for flat desktop overlays.
///
/// Also enables `GSK_DEBUG=full-redraw` when Cairo is active and `GSK_DEBUG`
/// is unset: under GTK 4.16+ automatic font rendering (`CAIRO_HINT_METRICS_OFF`
/// with slight FreeType hinting), glyphs at 1x scale can extend 1px outside
/// Pango's unhinted `GskTextNode` bounds, causing Cairo's incremental surface
/// damage tracking to clip redraws and leave stale 1px pixel ghosts.
///
/// Returns `true` if this call set `GSK_RENDERER`.
pub fn ensure_cairo_renderer() -> bool {
    let set_renderer = if env::var_os("GSK_RENDERER").is_none() {
        env::set_var("GSK_RENDERER", "cairo");
        SET_GSK_RENDERER.store(true, Ordering::Relaxed);
        true
    } else {
        false
    };

    let using_cairo = set_renderer
        || env::var("GSK_RENDERER")
            .map(|v| v.eq_ignore_ascii_case("cairo"))
            .unwrap_or(false);

    if using_cairo && env::var_os("GSK_DEBUG").is_none() {
        env::set_var("GSK_DEBUG", "full-redraw");
        SET_GSK_DEBUG.store(true, Ordering::Relaxed);
    }

    set_renderer
}

/// Remove any `GSK_RENDERER` / `GSK_DEBUG` defaults injected by `ensure_cairo_renderer()`
/// so child processes launched from overlays use their normal GTK4 renderer.
pub fn clear_cairo_renderer_env(cmd: &mut Command) {
    if SET_GSK_RENDERER.load(Ordering::Relaxed) {
        cmd.env_remove("GSK_RENDERER");
    }
    if SET_GSK_DEBUG.load(Ordering::Relaxed) {
        cmd.env_remove("GSK_DEBUG");
    }
}

/// Initialize GTK4 and verify `gtk4-layer-shell` compositor support.
pub fn init_layer_shell() -> Result<()> {
    gtk4::init().context("initialize GTK")?;
    if !gtk4_layer_shell::is_supported() {
        bail!("gtk-layer-shell is not supported on this compositor");
    }
    Ok(())
}

/// Install a CSS stylesheet on the default GDK display at `STYLE_PROVIDER_PRIORITY_APPLICATION`.
pub fn apply_css(css: &str) -> CssProvider {
    let provider = CssProvider::new();
    apply_css_with_provider(&provider, css);
    provider
}

/// Load `css` into an existing `CssProvider` and attach it to the default display.
pub fn apply_css_with_provider(provider: &CssProvider, css: &str) {
    provider.load_from_data(css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Run blocking `work` on a background OS thread and deliver its result onto the
/// GTK main thread without timer polling. Must be called from the GTK main thread.
pub fn spawn_to_main<T, F, H>(work: F, on_result: H)
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    H: FnOnce(T) + 'static,
{
    let main_ctx = glib::MainContext::default();
    let (tx, rx) = std::sync::mpsc::sync_channel::<T>(1);
    let cb_cell = std::rc::Rc::new(std::cell::RefCell::new(Some(on_result)));

    let slot = register_main_callback(move || {
        if let Ok(val) = rx.try_recv() {
            if let Some(cb) = cb_cell.borrow_mut().take() {
                cb(val);
            }
        }
    });

    thread::spawn(move || {
        let value = work();
        let _ = tx.send(value);
        main_ctx.invoke(move || {
            run_main_callback(slot);
        });
    });
}

std::thread_local! {
    static MAIN_CALLBACKS: std::cell::RefCell<Vec<Option<Box<dyn FnOnce()>>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn register_main_callback(f: impl FnOnce() + 'static) -> usize {
    MAIN_CALLBACKS.with(|cbs| {
        let mut cbs = cbs.borrow_mut();
        if let Some(idx) = cbs.iter().position(Option::is_none) {
            cbs[idx] = Some(Box::new(f));
            idx
        } else {
            cbs.push(Some(Box::new(f)));
            cbs.len() - 1
        }
    })
}

fn run_main_callback(slot: usize) {
    let cb = MAIN_CALLBACKS.with(|cbs| cbs.borrow_mut().get_mut(slot).and_then(Option::take));
    if let Some(cb) = cb {
        cb();
    }
}
