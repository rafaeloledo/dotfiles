use crate::audio::{self, AudioState};
use crate::clock;
use crate::config::{self, Config, CustomModuleConfig};
use crate::custom::{self, CustomOutput};
use crate::hypr::{self, ActiveWindowInfo, HyprEvent, HyprSnapshot};
use crate::subpixel::{self, BarLabel, HoverKind, SubpixelTheme};
use crate::sysinfo::{self, BatteryInfo, CpuReader, MemInfo, NetKind, NetReader, NetSnapshot};
use crate::tray::TrayManager;
use anyhow::{Context, Result};
use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CenterBox, CssProvider, EventControllerScroll,
    EventControllerScrollFlags, GestureClick, Orientation, Window,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

static WAKE_PENDING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static DRAIN_CB: RefCell<Option<Rc<dyn Fn()>>> = RefCell::new(None);
}

/// Wake the GTK4 main loop immediately from any background thread (zero idle polling).
pub fn notify_main_loop() {
    if !WAKE_PENDING.swap(true, Ordering::AcqRel) {
        glib::MainContext::default().invoke(|| {
            WAKE_PENDING.store(false, Ordering::Release);
            DRAIN_CB.with(|cb| {
                if let Some(f) = cb.borrow().as_ref() {
                    f();
                }
            });
        });
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SignalCmd {
    ToggleVisibility,
    Reload,
    RefreshCustom(i32),
}

struct CustomSlot {
    label: BarLabel,
    applied_classes: RefCell<Vec<String>>,
    hide_if_empty: bool,
}

struct BarWindow {
    window: Window,
    height: i32,
    exclusive: bool,
    use_subpixel: bool,
    subpixel_order: cairo::SubpixelOrder,
    clock_labels: Vec<BarLabel>,
    window_labels: Vec<BarLabel>,
    ws_boxes: Vec<GtkBox>,
    cpu_labels: Vec<BarLabel>,
    mem_labels: Vec<BarLabel>,
    net_labels: Vec<BarLabel>,
    audio_labels: Vec<BarLabel>,
    battery_labels: Vec<BarLabel>,
    custom_slots: HashMap<String, Vec<CustomSlot>>,
}

struct BarRuntime {
    config_path: PathBuf,
    style_path: PathBuf,
    config: Config,
    css_provider: CssProvider,
    subpixel_theme: Rc<Cell<SubpixelTheme>>,
    tray: Rc<RefCell<TrayManager>>,
    windows: Vec<BarWindow>,
    hidden: bool,
    last_hypr: Option<HyprSnapshot>,
    last_window: Option<ActiveWindowInfo>,
    last_audio: Option<AudioState>,
    last_cpu: u8,
    last_mem: MemInfo,
    last_net: Option<NetSnapshot>,
    last_battery: Option<BatteryInfo>,
    last_custom: HashMap<String, CustomOutput>,
    custom_tx: Sender<(String, CustomOutput)>,
    custom_in_flight: Arc<Mutex<HashSet<String>>>,
}

impl BarRuntime {
    fn reload_css(&self) {
        let css = config::load_css(&self.style_path);
        self.subpixel_theme.set(SubpixelTheme::from_css(&css));
        self.css_provider.load_from_data(&css);
        for bw in &self.windows {
            for lbl in &bw.clock_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.window_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.cpu_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.mem_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.net_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.audio_labels {
                lbl.refresh_style();
            }
            for lbl in &bw.battery_labels {
                lbl.refresh_style();
            }
            for slots in bw.custom_slots.values() {
                for slot in slots {
                    slot.label.refresh_style();
                }
            }
        }
    }

    fn rebuild_windows(&mut self) {
        for bw in self.windows.drain(..) {
            bw.window.close();
        }
        self.tray.borrow().clear_containers();

        let Some(display) = gdk::Display::default() else {
            return;
        };
        let monitors = display.monitors();
        let n = monitors.n_items();
        if n == 0 {
            let bw = self.build_window_for_monitor(None);
            bw.window.present();
            self.windows.push(bw);
        } else {
            for i in 0..n {
                if let Some(obj) = monitors.item(i) {
                    if let Ok(mon) = obj.downcast::<gdk::Monitor>() {
                        let bw = self.build_window_for_monitor(Some(mon));
                        if !self.hidden {
                            bw.window.present();
                        }
                        self.windows.push(bw);
                    }
                }
            }
        }

        // Paint cached state immediately so there is zero blank flash after rebuild.
        self.paint_clock();
        self.paint_hypr();
        self.paint_cpu();
        self.paint_memory();
        self.paint_network();
        self.paint_audio();
        self.paint_battery();
        for (name, out) in self.last_custom.clone() {
            self.paint_custom(&name, &out);
        }
    }

    fn build_window_for_monitor(&self, monitor: Option<gdk::Monitor>) -> BarWindow {
        let connector = monitor
            .as_ref()
            .and_then(|m| m.connector())
            .map(|s| s.to_string())
            .unwrap_or_default();

        let mon_override = self.config.monitors.get(&connector);
        let height = mon_override
            .and_then(|o| o.height)
            .unwrap_or(self.config.bar.height);
        let position = mon_override
            .and_then(|o| o.position.as_deref())
            .unwrap_or(&self.config.bar.position);
        let exclusive = self.config.bar.exclusive;

        let window = Window::builder()
            .title("yorhabar")
            .decorated(false)
            .resizable(true)
            .default_height(height)
            .build();
        window.add_css_class("yorhabar");
        if !connector.is_empty() {
            window.add_css_class(&format!("monitor-{connector}"));
        }
        if let Some(cls) = mon_override.and_then(|o| o.css_class.as_deref()) {
            for c in cls.split_whitespace() {
                window.add_css_class(c);
            }
        }

        window.init_layer_shell();
        if let Some(mon) = &monitor {
            window.set_monitor(Some(mon));
        }
        window.set_namespace(Some("yorhabar"));
        window.set_layer(parse_layer(&self.config.bar.layer));
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        if position == "bottom" {
            window.set_anchor(Edge::Bottom, true);
        } else {
            window.set_anchor(Edge::Top, true);
        }
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_exclusive_zone(if exclusive && !self.hidden { height } else { 0 });

        let center_box = CenterBox::new();
        center_box.add_css_class("bar-root");
        center_box.set_hexpand(true);
        center_box.set_height_request(height);

        let left_box = GtkBox::new(Orientation::Horizontal, 0);
        left_box.add_css_class("bar-left");
        left_box.set_valign(Align::Fill);

        let mid_box = GtkBox::new(Orientation::Horizontal, 0);
        mid_box.add_css_class("bar-center");
        mid_box.set_valign(Align::Fill);

        let right_box = GtkBox::new(Orientation::Horizontal, 0);
        right_box.add_css_class("bar-right");
        right_box.set_valign(Align::Fill);

        let use_subpixel = subpixel::monitor_uses_subpixel(monitor.as_ref());
        let subpixel_order = subpixel::subpixel_order_for_monitor(monitor.as_ref());

        let mut bw = BarWindow {
            window: window.clone(),
            height,
            exclusive,
            use_subpixel,
            subpixel_order,
            clock_labels: Vec::new(),
            window_labels: Vec::new(),
            ws_boxes: Vec::new(),
            cpu_labels: Vec::new(),
            mem_labels: Vec::new(),
            net_labels: Vec::new(),
            audio_labels: Vec::new(),
            battery_labels: Vec::new(),
            custom_slots: HashMap::new(),
        };

        for spec in &self.config.bar.left {
            self.append_module(spec, &left_box, &mut bw);
        }
        for spec in &self.config.bar.center {
            self.append_module(spec, &mid_box, &mut bw);
        }
        for spec in &self.config.bar.right {
            self.append_module(spec, &right_box, &mut bw);
        }

        center_box.set_start_widget(Some(&left_box));
        center_box.set_center_widget(Some(&mid_box));
        center_box.set_end_widget(Some(&right_box));
        window.set_child(Some(&center_box));

        bw
    }

    fn make_button(&self, text: &str, bw: &BarWindow) -> Button {
        if bw.use_subpixel {
            let btn = Button::new();
            let lbl = BarLabel::new(
                Some(text),
                true,
                bw.subpixel_order,
                self.subpixel_theme.clone(),
                HoverKind::WorkspaceButton,
                false,
            );
            lbl.set_valign(Align::Center);
            btn.set_child(Some(lbl.widget()));
            btn
        } else {
            Button::with_label(text)
        }
    }

    fn append_module(&self, spec: &str, target: &GtkBox, bw: &mut BarWindow) {
        if let Some(custom_name) = spec.strip_prefix("custom:") {
            if let Some(cfg) = self.config.custom.iter().find(|c| c.name == custom_name) {
                let lbl = make_module_label(
                    &format!("custom-{}", cfg.name),
                    bw,
                    self.subpixel_theme.clone(),
                );
                wire_custom_interactions(&lbl, cfg);
                if cfg.hide_if_empty {
                    lbl.set_visible(false);
                }
                target.append(lbl.widget());
                bw.custom_slots
                    .entry(cfg.name.clone())
                    .or_default()
                    .push(CustomSlot {
                        label: lbl,
                        applied_classes: RefCell::new(Vec::new()),
                        hide_if_empty: cfg.hide_if_empty,
                    });
            }
            return;
        }

        match spec {
            "clock" => {
                let lbl = BarLabel::new(
                    None,
                    bw.use_subpixel,
                    bw.subpixel_order,
                    self.subpixel_theme.clone(),
                    HoverKind::Module,
                    true,
                );
                lbl.add_css_class("mod-clock");
                lbl.set_valign(Align::Center);
                if let Some(cmd) = &self.config.clock.on_click {
                    lbl.add_css_class("clickable");
                    attach_click(lbl.widget(), Some(cmd.clone()), None, None);
                }
                target.append(lbl.widget());
                bw.clock_labels.push(lbl);
            }
            "sep" => {
                let lbl = BarLabel::new(
                    Some(&self.config.sep.text),
                    bw.use_subpixel,
                    bw.subpixel_order,
                    self.subpixel_theme.clone(),
                    HoverKind::None,
                    false,
                );
                lbl.add_css_class("mod-sep");
                lbl.set_valign(Align::Center);
                target.append(lbl.widget());
            }
            "window" => {
                let lbl = BarLabel::new(
                    Some(&self.config.window.empty),
                    bw.use_subpixel,
                    bw.subpixel_order,
                    self.subpixel_theme.clone(),
                    HoverKind::None,
                    false,
                );
                lbl.add_css_class("mod-window");
                lbl.set_valign(Align::Center);
                lbl.set_single_line_mode(true);
                target.append(lbl.widget());
                bw.window_labels.push(lbl);
            }
            "workspaces" => {
                let wrap = GtkBox::new(Orientation::Horizontal, 0);
                wrap.set_valign(Align::Fill);

                if self.config.workspaces.show_arrows {
                    let prev_btn = self.make_button(&self.config.workspaces.prev_icon, bw);
                    prev_btn.add_css_class("ws-arrow");
                    prev_btn.set_has_frame(false);
                    prev_btn.set_tooltip_text(Some("Previous workspace"));
                    let prev_cmd = self.config.workspaces.prev_cmd.clone();
                    prev_btn.connect_clicked(move |_| {
                        if let Some(cmd) = &prev_cmd {
                            custom::spawn_detached(cmd);
                        } else {
                            hypr::dispatch_async("dispatch workspace e-1");
                        }
                    });
                    wrap.append(&prev_btn);
                }

                let ws_box = GtkBox::new(Orientation::Horizontal, 0);
                ws_box.add_css_class("ws-box");
                ws_box.set_valign(Align::Fill);
                wrap.append(&ws_box);

                if self.config.workspaces.show_arrows {
                    let next_btn = self.make_button(&self.config.workspaces.next_icon, bw);
                    next_btn.add_css_class("ws-arrow");
                    next_btn.set_has_frame(false);
                    next_btn.set_tooltip_text(Some("Next workspace"));
                    let next_cmd = self.config.workspaces.next_cmd.clone();
                    next_btn.connect_clicked(move |_| {
                        if let Some(cmd) = &next_cmd {
                            custom::spawn_detached(cmd);
                        } else {
                            hypr::dispatch_async("dispatch workspace e+1");
                        }
                    });
                    wrap.append(&next_btn);
                }

                // Scroll wheel cycles workspaces asynchronously via Hyprland IPC
                let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
                scroll.connect_scroll(|_, _, dy| {
                    if dy < 0.0 {
                        hypr::dispatch_async("dispatch workspace e-1");
                    } else if dy > 0.0 {
                        hypr::dispatch_async("dispatch workspace e+1");
                    }
                    glib::Propagation::Stop
                });
                wrap.add_controller(scroll);

                target.append(&wrap);
                bw.ws_boxes.push(ws_box);
            }
            "cpu" => {
                let lbl = make_module_label("mod-cpu", bw, self.subpixel_theme.clone());
                if let Some(cmd) = &self.config.cpu.on_click {
                    lbl.add_css_class("clickable");
                    attach_click(lbl.widget(), Some(cmd.clone()), None, None);
                }
                target.append(lbl.widget());
                bw.cpu_labels.push(lbl);
            }
            "memory" => {
                let lbl = make_module_label("mod-memory", bw, self.subpixel_theme.clone());
                if let Some(cmd) = &self.config.memory.on_click {
                    lbl.add_css_class("clickable");
                    attach_click(lbl.widget(), Some(cmd.clone()), None, None);
                }
                target.append(lbl.widget());
                bw.mem_labels.push(lbl);
            }
            "network" => {
                let lbl = make_module_label("mod-network", bw, self.subpixel_theme.clone());
                if let Some(cmd) = &self.config.network.on_click {
                    lbl.add_css_class("clickable");
                    attach_click(lbl.widget(), Some(cmd.clone()), None, None);
                }
                lbl.set_visible(false);
                target.append(lbl.widget());
                bw.net_labels.push(lbl);
            }
            "audio" => {
                let lbl = make_module_label("mod-audio", bw, self.subpixel_theme.clone());
                lbl.add_css_class("clickable");
                attach_click(
                    lbl.widget(),
                    self.config.audio.on_click.clone(),
                    self.config.audio.on_right_click.clone(),
                    None,
                );
                let step = self.config.audio.scroll_step as i32;
                let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
                scroll.connect_scroll(move |_, _, dy| {
                    if dy < 0.0 {
                        audio::adjust_volume(step);
                    } else if dy > 0.0 {
                        audio::adjust_volume(-step);
                    }
                    glib::Propagation::Stop
                });
                lbl.add_controller(scroll);
                target.append(lbl.widget());
                bw.audio_labels.push(lbl);
            }
            "battery" => {
                let lbl = make_module_label("mod-battery", bw, self.subpixel_theme.clone());
                lbl.set_visible(false);
                target.append(lbl.widget());
                bw.battery_labels.push(lbl);
            }
            "tray" => {
                let tray_box = self
                    .tray
                    .borrow()
                    .create_widget(self.config.tray.icon_size, self.config.tray.spacing);
                target.append(&tray_box);
            }
            _ => {}
        }
    }

    fn toggle_visibility(&mut self) {
        self.hidden = !self.hidden;
        for bw in &self.windows {
            if self.hidden {
                bw.window.set_exclusive_zone(0);
                bw.window.set_visible(false);
            } else {
                bw.window
                    .set_exclusive_zone(if bw.exclusive { bw.height } else { 0 });
                bw.window.set_visible(true);
                bw.window.present();
            }
        }
    }

    fn paint_clock(&self) {
        let now_str = clock::format_now(&self.config.clock);
        for bw in &self.windows {
            for lbl in &bw.clock_labels {
                lbl.set_text(&now_str);
            }
        }
    }

    fn paint_clock_calendar(&self) {
        if !self.config.clock.calendar {
            return;
        }
        let cal = clock::calendar_tooltip_pango(&self.config.clock);
        for bw in &self.windows {
            for lbl in &bw.clock_labels {
                lbl.set_tooltip_markup(Some(&cal));
            }
        }
    }

    fn paint_hypr(&self) {
        self.paint_workspaces();
        self.paint_active_window();
    }

    fn paint_workspaces(&self) {
        if let Some(snap) = &self.last_hypr {
            for bw in &self.windows {
                for ws_box in &bw.ws_boxes {
                    while let Some(child) = ws_box.first_child() {
                        ws_box.remove(&child);
                    }
                    for ws in &snap.workspaces {
                        let btn = self.make_button(&ws.name, bw);
                        btn.add_css_class("ws-btn");
                        btn.set_has_frame(false);
                        if ws.active {
                            btn.add_css_class("active");
                        }
                        if ws.urgent {
                            btn.add_css_class("urgent");
                        }
                        let id = ws.id;
                        btn.connect_clicked(move |_| {
                            hypr::dispatch_workspace(id);
                        });
                        ws_box.append(&btn);
                    }
                }
            }
        }
    }

    fn paint_active_window(&self) {
        let win = self
            .last_window
            .as_ref()
            .or_else(|| self.last_hypr.as_ref().map(|s| &s.active_window));
        let (rendered, full_tooltip) = if let Some(w) = win {
            let text = hypr::format_window(
                &w.class,
                &w.title,
                &self.config.window.format,
                &self.config.window.empty,
                self.config.window.max_length,
            );
            let tt = if w.title.is_empty() && w.class.is_empty() {
                None
            } else {
                Some(format!("{}\n{}", w.class, w.title))
            };
            (text, tt)
        } else {
            (self.config.window.empty.clone(), None)
        };

        for bw in &self.windows {
            for lbl in &bw.window_labels {
                lbl.set_text(&rendered);
                lbl.set_tooltip_text(full_tooltip.as_deref());
            }
        }
    }

    fn paint_cpu(&self) {
        let usage = self.last_cpu;
        let text = sysinfo::format_cpu(&self.config.cpu.format, usage);
        for bw in &self.windows {
            for lbl in &bw.cpu_labels {
                lbl.set_text(&text);
                lbl.remove_css_class("warn");
                lbl.remove_css_class("critical");
                if usage >= self.config.cpu.crit {
                    lbl.add_css_class("critical");
                } else if usage >= self.config.cpu.warn {
                    lbl.add_css_class("warn");
                }
            }
        }
    }

    fn paint_memory(&self) {
        let mem = self.last_mem;
        let text = sysinfo::format_memory(&self.config.memory.format, mem);
        let tip = format!(
            "used  {:.2} G\nfree  {:.2} G\ntotal {:.2} G",
            mem.used_gib, mem.avail_gib, mem.total_gib
        );
        for bw in &self.windows {
            for lbl in &bw.mem_labels {
                lbl.set_text(&text);
                lbl.set_tooltip_text(Some(&tip));
                lbl.remove_css_class("warn");
                lbl.remove_css_class("critical");
                if mem.used_pct >= self.config.memory.crit {
                    lbl.add_css_class("critical");
                } else if mem.used_pct >= self.config.memory.warn {
                    lbl.add_css_class("warn");
                }
            }
        }
    }

    fn paint_network(&self) {
        let Some(net) = &self.last_net else {
            return;
        };
        let (text, tooltip, disconnected) = match &net.kind {
            NetKind::Wifi { essid, signal_pct } => {
                let t = self
                    .config
                    .network
                    .wifi_format
                    .replace("{essid}", essid)
                    .replace("{iface}", &net.iface);
                let sig = signal_pct
                    .map(|p| format!("{p}%"))
                    .unwrap_or_else(|| "--".into());
                let tip = format!(
                    "SSID: {essid}\nSignal: {sig}\n{}  ↑{}  ↓{}",
                    net.ip,
                    sysinfo::format_rate(net.tx_bps),
                    sysinfo::format_rate(net.rx_bps),
                );
                (t, Some(tip), false)
            }
            NetKind::Ethernet => {
                let t = self
                    .config
                    .network
                    .ethernet_format
                    .replace("{iface}", &net.iface)
                    .replace("{ip}", &net.ip);
                let tip = format!(
                    "{} ({})\n↑{}  ↓{}",
                    net.iface,
                    net.ip,
                    sysinfo::format_rate(net.tx_bps),
                    sysinfo::format_rate(net.rx_bps),
                );
                (t, Some(tip), false)
            }
            NetKind::Disconnected => (
                self.config.network.disconnected_format.clone(),
                Some("Disconnected".into()),
                true,
            ),
        };

        for bw in &self.windows {
            for lbl in &bw.net_labels {
                if text.is_empty() {
                    lbl.set_visible(false);
                } else {
                    lbl.set_visible(true);
                    lbl.set_text(&text);
                    lbl.set_tooltip_text(tooltip.as_deref());
                }
                if disconnected {
                    lbl.add_css_class("disconnected");
                } else {
                    lbl.remove_css_class("disconnected");
                }
            }
        }
    }

    fn paint_audio(&self) {
        let Some(st) = &self.last_audio else {
            return;
        };
        let text = st.format_label(&self.config.audio.format, &self.config.audio.muted_format);
        let tip = format!("{}\n{}%", st.description, st.volume);
        for bw in &self.windows {
            for lbl in &bw.audio_labels {
                lbl.set_text(&text);
                lbl.set_tooltip_text(Some(&tip));
                if st.muted {
                    lbl.add_css_class("muted");
                } else {
                    lbl.remove_css_class("muted");
                }
            }
        }
    }

    fn paint_battery(&self) {
        let Some(bat) = &self.last_battery else {
            for bw in &self.windows {
                for lbl in &bw.battery_labels {
                    lbl.set_visible(false);
                }
            }
            return;
        };

        let icon = sysinfo::battery_icon(bat.capacity, &bat.status);
        let text = format!("{icon}  {}%", bat.capacity);
        let tip = match bat.power_watts {
            Some(w) => format!("{}\n{}% · {:.1} W", bat.status, bat.capacity, w),
            None => format!("{}\n{}%", bat.status, bat.capacity),
        };

        for bw in &self.windows {
            for lbl in &bw.battery_labels {
                lbl.set_visible(true);
                lbl.set_text(&text);
                lbl.set_tooltip_text(Some(&tip));
                for c in ["good", "warning", "critical", "charging", "plugged"] {
                    lbl.remove_css_class(c);
                }
                match bat.status.as_str() {
                    "Charging" => lbl.add_css_class("charging"),
                    "Full" | "Not charging" => lbl.add_css_class("plugged"),
                    _ if bat.capacity <= self.config.battery.crit => lbl.add_css_class("critical"),
                    _ if bat.capacity <= self.config.battery.warn => lbl.add_css_class("warning"),
                    _ if bat.capacity >= self.config.battery.good => lbl.add_css_class("good"),
                    _ => {}
                }
            }
        }
    }

    fn paint_custom(&self, name: &str, out: &CustomOutput) {
        for bw in &self.windows {
            let Some(slots) = bw.custom_slots.get(name) else {
                continue;
            };
            for slot in slots {
                if slot.hide_if_empty && out.text.trim().is_empty() {
                    slot.label.set_visible(false);
                } else {
                    slot.label.set_visible(true);
                    slot.label.set_text(&out.text);
                }

                if let Some(tip) = &out.tooltip {
                    // Use Pango markup if valid (supports ddc-slider & ngrok-ddc rich tooltips)
                    if gtk4::pango::parse_markup(tip, '\0').is_ok() {
                        slot.label.set_tooltip_markup(Some(tip));
                    } else {
                        slot.label.set_tooltip_text(Some(tip));
                    }
                } else {
                    slot.label.set_tooltip_text(None);
                }

                let mut prev = slot.applied_classes.borrow_mut();
                for old in prev.drain(..) {
                    slot.label.remove_css_class(&old);
                }
                for cls in &out.classes {
                    slot.label.add_css_class(cls);
                    prev.push(cls.clone());
                }
            }
        }
    }

    fn trigger_custom(&self, cfg: &CustomModuleConfig) {
        let name = cfg.name.clone();
        {
            let mut in_flight = self
                .custom_in_flight
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if !in_flight.insert(name.clone()) {
                return;
            }
        }
        let exec = cfg.exec.clone();
        let tx = self.custom_tx.clone();
        let in_flight = self.custom_in_flight.clone();
        thread::spawn(move || {
            let out = custom::run_exec(&exec);
            {
                let mut guard = in_flight.lock().unwrap_or_else(|e| e.into_inner());
                guard.remove(&name);
            }
            let _ = tx.send((name, out));
            notify_main_loop();
        });
    }

    fn trigger_all_customs(&self) {
        for cfg in &self.config.custom {
            self.trigger_custom(cfg);
        }
    }

    fn trigger_custom_by_signal(&self, sig: i32) {
        for cfg in &self.config.custom {
            if cfg.signal == Some(sig) {
                self.trigger_custom(cfg);
            }
        }
    }
}

pub fn run(config_path: PathBuf, style_path: PathBuf, sig_rx: Receiver<SignalCmd>) -> Result<()> {
    yorha_ui::gtk::init_layer_shell()?;

    let cfg = config::load_config(&config_path)?;
    let display = gdk::Display::default().context("no Wayland display")?;
    let initial_css = config::load_css(&style_path);
    let subpixel_theme = Rc::new(Cell::new(SubpixelTheme::from_css(&initial_css)));
    let css_provider = CssProvider::new();
    yorha_ui::gtk::apply_css_with_provider(&css_provider, &initial_css);

    let tray = TrayManager::start();
    let (custom_tx, custom_rx) = mpsc::channel::<(String, CustomOutput)>();

    let runtime = Rc::new(RefCell::new(BarRuntime {
        config_path,
        style_path,
        config: cfg,
        css_provider,
        subpixel_theme,
        tray,
        windows: Vec::new(),
        hidden: false,
        last_hypr: None,
        last_window: None,
        last_audio: None,
        last_cpu: 0,
        last_mem: sysinfo::read_memory(),
        last_net: None,
        last_battery: sysinfo::read_battery(),
        last_custom: HashMap::new(),
        custom_tx,
        custom_in_flight: Arc::new(Mutex::new(HashSet::new())),
    }));

    runtime.borrow_mut().rebuild_windows();
    runtime.borrow().paint_clock_calendar();
    runtime.borrow().trigger_all_customs();

    // Monitor hotplug / TABLET switch listener
    let monitors = display.monitors();
    monitors.connect_items_changed({
        let runtime = runtime.clone();
        move |_, _, _, _| {
            runtime.borrow_mut().rebuild_windows();
        }
    });

    // Event-driven Hyprland IPC listener
    let (hypr_tx, hypr_rx) = mpsc::channel::<HyprEvent>();
    hypr::spawn_listener(hypr_tx);

    // Event-driven PipeWire/PulseAudio listener
    let (audio_tx, audio_rx) = mpsc::channel::<AudioState>();
    audio::spawn_listener(audio_tx);

    // Register pure event-driven drain callback (zero polling wakeups when idle).
    let drain_fn: Rc<dyn Fn()> = Rc::new({
        let runtime = runtime.clone();
        move || {
            let mut rt = runtime.borrow_mut();

            while let Ok(ev) = hypr_rx.try_recv() {
                match ev {
                    HyprEvent::Snapshot(snap) => {
                        rt.last_window = Some(snap.active_window.clone());
                        rt.last_hypr = Some(snap);
                        rt.paint_hypr();
                    }
                    HyprEvent::ActiveWindow(win) => {
                        rt.last_window = Some(win);
                        rt.paint_active_window();
                    }
                    HyprEvent::MonitorsChanged => {
                        // GDK's display.monitors().connect_items_changed already rebuilds windows.
                    }
                }
            }

            while let Ok(aud) = audio_rx.try_recv() {
                rt.last_audio = Some(aud);
                rt.paint_audio();
            }

            while let Ok((name, out)) = custom_rx.try_recv() {
                rt.paint_custom(&name, &out);
                rt.last_custom.insert(name, out);
            }

            while let Ok(cmd) = sig_rx.try_recv() {
                match cmd {
                    SignalCmd::ToggleVisibility => rt.toggle_visibility(),
                    SignalCmd::Reload => {
                        if let Ok(new_cfg) = config::load_config(&rt.config_path) {
                            rt.config = new_cfg;
                        }
                        rt.reload_css();
                        rt.rebuild_windows();
                        rt.paint_clock_calendar();
                        rt.trigger_all_customs();
                    }
                    SignalCmd::RefreshCustom(sig) => {
                        rt.trigger_custom_by_signal(sig);
                    }
                }
            }
        }
    });
    DRAIN_CB.with(|cb| *cb.borrow_mut() = Some(drain_fn.clone()));
    drain_fn();

    // Clock timer (1s) + calendar tooltip refresh every 60s
    let clock_ticks = Rc::new(Cell::new(0u64));
    let clock_interval = runtime.borrow().config.clock.interval.max(1) as u32;
    glib::timeout_add_seconds_local(clock_interval, {
        let runtime = runtime.clone();
        let clock_ticks = clock_ticks.clone();
        move || {
            let rt = runtime.borrow();
            rt.paint_clock();
            let t = clock_ticks.get().wrapping_add(1);
            clock_ticks.set(t);
            if t % 60 == 0 {
                rt.paint_clock_calendar();
            }
            ControlFlow::Continue
        }
    });

    // CPU native /proc/stat timer
    let cpu_reader = Rc::new(RefCell::new(CpuReader::default()));
    {
        let usage = cpu_reader.borrow_mut().sample();
        let mut rt = runtime.borrow_mut();
        rt.last_cpu = usage;
        rt.paint_cpu();
    }
    let cpu_interval = runtime.borrow().config.cpu.interval.max(1) as u32;
    glib::timeout_add_seconds_local(cpu_interval, {
        let runtime = runtime.clone();
        let cpu_reader = cpu_reader.clone();
        move || {
            let usage = cpu_reader.borrow_mut().sample();
            let mut rt = runtime.borrow_mut();
            rt.last_cpu = usage;
            rt.paint_cpu();
            ControlFlow::Continue
        }
    });

    // Memory native /proc/meminfo timer
    let mem_interval = runtime.borrow().config.memory.interval.max(1) as u32;
    glib::timeout_add_seconds_local(mem_interval, {
        let runtime = runtime.clone();
        move || {
            let mem = sysinfo::read_memory();
            let mut rt = runtime.borrow_mut();
            rt.last_mem = mem;
            rt.paint_memory();
            ControlFlow::Continue
        }
    });

    // Network native /sys/class/net + nmcli sampler (runs off GTK main thread)
    let net_reader = Arc::new(Mutex::new(NetReader::default()));
    let net_busy = Arc::new(AtomicBool::new(false));
    let trigger_net = {
        let runtime = runtime.clone();
        let net_reader = net_reader.clone();
        let net_busy = net_busy.clone();
        Rc::new(move || {
            if net_busy.swap(true, Ordering::AcqRel) {
                return;
            }
            let reader = net_reader.clone();
            let busy = net_busy.clone();
            let rt_ref = runtime.clone();
            yorha_ui::gtk::spawn_to_main(
                move || {
                    let snap = reader.lock().unwrap_or_else(|e| e.into_inner()).sample();
                    busy.store(false, Ordering::Release);
                    snap
                },
                move |net| {
                    let mut rt = rt_ref.borrow_mut();
                    rt.last_net = Some(net);
                    rt.paint_network();
                },
            );
        })
    };
    trigger_net();
    let net_interval = runtime.borrow().config.network.interval.max(1) as u32;
    glib::timeout_add_seconds_local(net_interval, {
        let trigger_net = trigger_net.clone();
        move || {
            trigger_net();
            ControlFlow::Continue
        }
    });

    // Battery native /sys/class/power_supply timer (only polls if battery exists)
    if runtime.borrow().last_battery.is_some() {
        let bat_interval = runtime.borrow().config.battery.interval.max(2) as u32;
        glib::timeout_add_seconds_local(bat_interval, {
            let runtime = runtime.clone();
            move || {
                let bat = sysinfo::read_battery();
                let mut rt = runtime.borrow_mut();
                rt.last_battery = bat;
                rt.paint_battery();
                ControlFlow::Continue
            }
        });
    }

    // Periodic timers for custom modules with interval > 0
    let custom_timers: Vec<(String, u64)> = runtime
        .borrow()
        .config
        .custom
        .iter()
        .filter(|c| c.interval > 0)
        .map(|c| (c.name.clone(), c.interval))
        .collect();

    for (name, interval) in custom_timers {
        glib::timeout_add_seconds_local(interval as u32, {
            let runtime = runtime.clone();
            move || {
                let rt = runtime.borrow();
                if let Some(cfg) = rt.config.custom.iter().find(|c| c.name == name) {
                    rt.trigger_custom(cfg);
                }
                ControlFlow::Continue
            }
        });
    }

    let main_loop = glib::MainLoop::new(None, false);
    main_loop.run();
    Ok(())
}

fn make_module_label(
    class: &str,
    bw: &BarWindow,
    theme: Rc<Cell<SubpixelTheme>>,
) -> BarLabel {
    let lbl = BarLabel::new(
        None,
        bw.use_subpixel,
        bw.subpixel_order,
        theme,
        HoverKind::Module,
        false,
    );
    lbl.add_css_class("module");
    lbl.add_css_class(class);
    lbl.set_valign(Align::Center);
    lbl.set_single_line_mode(true);
    lbl
}

fn attach_click(
    widget: &impl IsA<gtk4::Widget>,
    left: Option<String>,
    right: Option<String>,
    middle: Option<String>,
) {
    if left.is_none() && right.is_none() && middle.is_none() {
        return;
    }
    let gesture = GestureClick::builder().button(0).build();
    gesture.connect_released(move |g, _, _, _| {
        let cmd = match g.current_button() {
            1 => left.as_deref(),
            2 => middle.as_deref(),
            3 => right.as_deref(),
            _ => None,
        };
        if let Some(cmd) = cmd {
            custom::spawn_detached(cmd);
        }
    });
    widget.add_controller(gesture);
}

fn wire_custom_interactions(lbl: &BarLabel, cfg: &CustomModuleConfig) {
    if cfg.on_click.is_some() || cfg.on_right_click.is_some() || cfg.on_middle_click.is_some() {
        lbl.add_css_class("clickable");
        attach_click(
            lbl.widget(),
            cfg.on_click.clone(),
            cfg.on_right_click.clone(),
            cfg.on_middle_click.clone(),
        );
    }

    if cfg.on_scroll_up.is_some() || cfg.on_scroll_down.is_some() {
        let up = cfg.on_scroll_up.clone();
        let down = cfg.on_scroll_down.clone();
        let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        scroll.connect_scroll(move |_, _, dy| {
            if dy < 0.0 {
                if let Some(cmd) = &up {
                    custom::spawn_detached(cmd);
                }
            } else if dy > 0.0 {
                if let Some(cmd) = &down {
                    custom::spawn_detached(cmd);
                }
            }
            glib::Propagation::Stop
        });
        lbl.add_controller(scroll);
    }
}

fn parse_layer(name: &str) -> Layer {
    match name.to_lowercase().as_str() {
        "background" => Layer::Background,
        "bottom" => Layer::Bottom,
        "overlay" => Layer::Overlay,
        _ => Layer::Top,
    }
}
