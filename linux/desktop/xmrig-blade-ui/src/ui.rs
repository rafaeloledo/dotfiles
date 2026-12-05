use crate::backend::{
    self, escape_pango, format_diff, format_hashrate, format_uptime, render_sparkline, BladeInfo,
    DaemonStatus, LaunchOptions, ThreadProfile, ThreadRate,
};
use crate::theme::{
    self, AMBER, CYAN, FG0, FG1, FG_DIM, GOLD, GREEN, RED, WINDOW_WIDTH_PX,
};
use anyhow::{Context, Result};
use gtk4::gdk::Key;
use gtk4::glib::{self, MainLoop};
use gtk4::pango::EllipsizeMode;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, EventControllerKey, GestureClick, Label, Orientation,
    PropagationPhase, Window, WindowHandle,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

const SPARKLINE_WIDTH: usize = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitialMode {
    Mine,
    Bench,
    Gen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    StartMine,
    BenchBg,
    SweepBg,
    CopyCmd,
    StopOrRestore,
}

const ACTIONS: [ActionKind; 5] = [
    ActionKind::StartMine,
    ActionKind::BenchBg,
    ActionKind::SweepBg,
    ActionKind::CopyCmd,
    ActionKind::StopOrRestore,
];

struct ActionRowWidgets {
    container: GtkBox,
    tag: Label,
    title: Label,
    desc: Label,
}

struct AppState {
    info: BladeInfo,
    status: DaemonStatus,
    selected_threads: usize,
    selected_action: usize,
    opts: LaunchOptions,
    digit_buf: String,
    digit_ts: Option<Instant>,
    hr_history: VecDeque<f64>,
    last_session_key: (u32, usize),
    logs_user_override: Option<bool>,
}

impl AppState {
    fn current_profile(&self) -> Option<&ThreadProfile> {
        self.info
            .profiles
            .iter()
            .find(|p| p.threads == self.selected_threads)
            .or_else(|| self.info.profiles.first())
    }

    fn ingest_status(&mut self, new_status: DaemonStatus) {
        let key = (new_status.pid, new_status.threads);
        if !new_status.active || key != self.last_session_key {
            self.hr_history.clear();
            self.last_session_key = key;
        }
        if new_status.active
            && new_status.mode == "mine"
            && !new_status.paused
            && new_status.hashrate_10s > 0.0
        {
            if self.hr_history.len() >= SPARKLINE_WIDTH {
                self.hr_history.pop_front();
            }
            self.hr_history.push_back(new_status.hashrate_10s);
        }
        self.status = new_status;
    }

    fn logs_visible(&self) -> bool {
        if let Some(explicit) = self.logs_user_override {
            return explicit;
        }
        if !self.status.active {
            return false;
        }
        self.status.state == "isolating"
            || self.status.mode != "mine"
            || (self.status.mode == "mine"
                && !self.status.paused
                && self.status.hashrate_10s <= 0.0)
    }
}

enum UiEvent {
    Info(BladeInfo),
    Status(DaemonStatus),
    Toast(String, bool),
}

pub fn run(initial_mode: Option<InitialMode>, on_exit: impl Fn() + 'static) -> Result<()> {
    // Stale-while-revalidate: open instantly from cached CPU topology/profiles when
    // available, then refresh fresh governor/temp/systemd info asynchronously.
    let (info, used_cache) = match backend::load_cached_info() {
        Some(cached) => (cached, true),
        None => (
            backend::load_info().context("load hardware topology from xmrig-blade")?,
            false,
        ),
    };
    let status = backend::load_status().unwrap_or_default();

    glib::set_prgname(Some("xmrig-blade-ui"));
    glib::set_application_name("XMRIG-BLADE Manager");
    gtk4::init().context("initialize GTK4")?;

    let initial_threads =
        if status.active && status.threads >= 1 && status.threads <= info.logical_cpus {
            status.threads
        } else {
            info.default_threads.clamp(1, info.logical_cpus.max(1))
        };

    let initial_action = match initial_mode {
        Some(InitialMode::Bench) => 1,
        Some(InitialMode::Gen) => 3,
        Some(InitialMode::Mine) | None => 0,
    };

    let mut initial_state = AppState {
        info: info.clone(),
        status: DaemonStatus::default(),
        selected_threads: initial_threads,
        selected_action: initial_action,
        opts: LaunchOptions::default(),
        digit_buf: String::new(),
        digit_ts: None,
        hr_history: VecDeque::with_capacity(SPARKLINE_WIDTH),
        last_session_key: (0, 0),
        logs_user_override: None,
    };
    initial_state.ingest_status(status);
    let state = Rc::new(RefCell::new(initial_state));

    let window = Window::builder()
        .title("YORHA // XMRIG-BLADE MANAGER")
        .default_width(WINDOW_WIDTH_PX)
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("blade-window");

    apply_css(&window);

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("blade-root");

    // 1. Draggable HUD Header
    let header_handle = WindowHandle::new();
    let header = GtkBox::new(Orientation::Horizontal, 8);
    header.add_css_class("blade-header");

    let hud_tag = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\" weight=\"bold\">◈</span>  \
             <span foreground=\"{FG0}\" weight=\"bold\">YORHA</span> \
             <span foreground=\"{FG1}\">// XMRIG-BLADE MANAGER</span>"
        ))
        .build();
    hud_tag.add_css_class("blade-hud-tag");

    let hw_badge = Label::builder()
        .use_markup(true)
        .halign(Align::End)
        .build();
    hw_badge.add_css_class("blade-hw-badge");

    let close_btn = Button::with_label("×");
    close_btn.add_css_class("blade-close-btn");
    close_btn.set_can_focus(false);
    close_btn.set_tooltip_text(Some("Close manager (Esc) — background miner stays active"));

    header.append(&hud_tag);
    header.append(&hw_badge);
    header.append(&close_btn);
    header_handle.set_child(Some(&header));
    root.append(&header_handle);

    // 2A. Standby / Pending Restore Bar (visible when idle)
    let status_bar = GtkBox::new(Orientation::Horizontal, 10);
    status_bar.add_css_class("blade-status-bar");

    let status_label = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    status_label.add_css_class("blade-status-label");

    let standby_logs_btn = Button::with_label("LOGS [g]");
    standby_logs_btn.add_css_class("blade-ctrl-btn");
    standby_logs_btn.add_css_class("blade-ctrl-btn-dim");
    standby_logs_btn.set_can_focus(false);

    status_bar.append(&status_label);
    status_bar.append(&standby_logs_btn);
    root.append(&status_bar);

    // 2B. Live Telemetry Hero Card (visible when active)
    let hero_box = GtkBox::new(Orientation::Vertical, 6);
    hero_box.add_css_class("blade-hero");

    let hero_top = GtkBox::new(Orientation::Horizontal, 10);

    let hero_left = GtkBox::new(Orientation::Vertical, 2);
    hero_left.set_hexpand(true);

    let hero_hr_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    hero_hr_lbl.add_css_class("blade-hero-hr");

    let hero_sub_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    hero_sub_lbl.add_css_class("blade-hero-sub");

    hero_left.append(&hero_hr_lbl);
    hero_left.append(&hero_sub_lbl);

    let hero_btns = GtkBox::new(Orientation::Horizontal, 6);
    hero_btns.set_valign(Align::Center);

    let pause_btn = Button::with_label("PAUSE [p]");
    pause_btn.add_css_class("blade-ctrl-btn");
    pause_btn.set_can_focus(false);

    let logs_btn = Button::with_label("LOGS [g]");
    logs_btn.add_css_class("blade-ctrl-btn");
    logs_btn.add_css_class("blade-ctrl-btn-dim");
    logs_btn.set_can_focus(false);

    let stop_btn = Button::with_label("STOP [x]");
    stop_btn.add_css_class("blade-stop-btn");
    stop_btn.set_can_focus(false);

    hero_btns.append(&pause_btn);
    hero_btns.append(&logs_btn);
    hero_btns.append(&stop_btn);

    hero_top.append(&hero_left);
    hero_top.append(&hero_btns);

    let spark_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    spark_lbl.add_css_class("blade-sparkline");

    let telemetry_sys_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    telemetry_sys_lbl.add_css_class("blade-telemetry-line");

    let telemetry_pool_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .single_line_mode(true)
        .build();
    telemetry_pool_lbl.add_css_class("blade-telemetry-line");

    let thread_rates_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Fill)
        .xalign(0.0)
        .wrap(true)
        .build();
    thread_rates_lbl.add_css_class("blade-threads-line");

    hero_box.append(&hero_top);
    hero_box.append(&spark_lbl);
    hero_box.append(&telemetry_sys_lbl);
    hero_box.append(&telemetry_pool_lbl);
    hero_box.append(&thread_rates_lbl);
    root.append(&hero_box);

    // 2C. Collapsible Live Log Drawer
    let logs_box = GtkBox::new(Orientation::Vertical, 4);
    logs_box.add_css_class("blade-logs-box");
    logs_box.set_visible(false);

    let logs_title = Label::builder()
        .halign(Align::Start)
        .label("LIVE LOG STREAM")
        .build();
    logs_title.add_css_class("blade-section-title");

    let logs_text_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .wrap(true)
        .build();
    logs_text_lbl.add_css_class("blade-logs-text");

    logs_box.append(&logs_title);
    logs_box.append(&logs_text_lbl);
    root.append(&logs_box);

    // 3. Thread Selector Strip
    let thread_section = GtkBox::new(Orientation::Vertical, 8);
    thread_section.add_css_class("blade-section");

    let thread_top = GtkBox::new(Orientation::Horizontal, 8);
    let thread_title = Label::builder()
        .halign(Align::Start)
        .hexpand(true)
        .label("THREAD ALLOCATION")
        .build();
    thread_title.add_css_class("blade-section-title");

    let cpu_model_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::End)
        .ellipsize(EllipsizeMode::End)
        .label(format!(
            "<span foreground=\"{FG1}\">{}</span>",
            escape_pango(&info.cpu_model)
        ))
        .build();
    cpu_model_lbl.add_css_class("blade-meta-line");

    thread_top.append(&thread_title);
    thread_top.append(&cpu_model_lbl);

    let pills_row = GtkBox::new(Orientation::Horizontal, 4);
    let minus_btn = Button::with_label("−");
    minus_btn.add_css_class("blade-step-btn");
    minus_btn.set_can_focus(false);
    pills_row.append(&minus_btn);

    let mut pill_buttons: Vec<(usize, Button)> = Vec::with_capacity(info.logical_cpus);
    for n in 1..=info.logical_cpus {
        let btn = Button::with_label(&n.to_string());
        btn.add_css_class("blade-pill");
        btn.set_hexpand(true);
        btn.set_can_focus(false);
        if n >= info.phys_cores.saturating_sub(2) && n <= info.l3_max_threads {
            btn.add_css_class("blade-pill-sweet");
        } else if n > info.l3_max_threads {
            btn.add_css_class("blade-pill-over");
        }
        pills_row.append(&btn);
        pill_buttons.push((n, btn));
    }

    let plus_btn = Button::with_label("+");
    plus_btn.add_css_class("blade-step-btn");
    plus_btn.set_can_focus(false);
    pills_row.append(&plus_btn);

    thread_section.append(&thread_top);
    thread_section.append(&pills_row);
    root.append(&thread_section);

    // 4. Core Affinity & Tuning Preview Panel
    let preview_box = GtkBox::new(Orientation::Vertical, 4);
    preview_box.add_css_class("blade-preview");

    let preview_top = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .build();
    preview_top.add_css_class("blade-core-map");

    let core_map_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .wrap(true)
        .build();
    core_map_lbl.add_css_class("blade-core-map");

    let strategy_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .build();
    strategy_lbl.add_css_class("blade-meta-line");

    preview_box.append(&preview_top);
    preview_box.append(&core_map_lbl);
    preview_box.append(&strategy_lbl);
    root.append(&preview_box);

    // 5. Operations List
    let actions_box = GtkBox::new(Orientation::Vertical, 0);
    actions_box.add_css_class("blade-actions");

    let mut action_rows: Vec<ActionRowWidgets> = Vec::with_capacity(ACTIONS.len());
    for _ in 0..ACTIONS.len() {
        let container = GtkBox::new(Orientation::Horizontal, 0);
        container.add_css_class("blade-row");

        let tag = Label::builder()
            .use_markup(true)
            .halign(Align::Start)
            .width_chars(4)
            .build();
        tag.add_css_class("blade-row-tag");

        let title = Label::builder()
            .use_markup(true)
            .halign(Align::Start)
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        title.add_css_class("blade-row-title");

        let desc = Label::builder()
            .use_markup(true)
            .halign(Align::End)
            .ellipsize(EllipsizeMode::End)
            .build();
        desc.add_css_class("blade-row-desc");

        container.append(&tag);
        container.append(&title);
        container.append(&desc);
        actions_box.append(&container);

        action_rows.push(ActionRowWidgets {
            container,
            tag,
            title,
            desc,
        });
    }
    root.append(&actions_box);

    // 6. Runtime Option Toggles
    let opts_bar = GtkBox::new(Orientation::Horizontal, 8);
    opts_bar.add_css_class("blade-options-bar");

    let opts_lbl = Label::builder()
        .halign(Align::Start)
        .label("FLAGS")
        .build();
    opts_lbl.add_css_class("blade-section-title");

    let opt_no_isolate = Button::with_label("[ ] --no-isolate");
    opt_no_isolate.add_css_class("blade-opt-toggle");
    opt_no_isolate.set_can_focus(false);

    let opt_keep_bt = Button::with_label("[ ] --keep-bt");
    opt_keep_bt.add_css_class("blade-opt-toggle");
    opt_keep_bt.set_can_focus(false);

    let opt_theoretical = Button::with_label("[ ] --theoretical");
    opt_theoretical.add_css_class("blade-opt-toggle");
    opt_theoretical.set_can_focus(false);

    opts_bar.append(&opts_lbl);
    opts_bar.append(&opt_no_isolate);
    opts_bar.append(&opt_keep_bt);
    opts_bar.append(&opt_theoretical);
    root.append(&opts_bar);

    // 7. Inline Toast
    let toast_lbl = Label::builder()
        .halign(Align::Start)
        .xalign(0.0)
        .ellipsize(EllipsizeMode::End)
        .visible(false)
        .build();
    toast_lbl.add_css_class("blade-toast");
    root.append(&toast_lbl);

    // 8. Footer
    let footer = GtkBox::new(Orientation::Horizontal, 8);
    footer.add_css_class("blade-footer");
    let footer_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\">←/→</span> <span foreground=\"{FG1}\">threads</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">↑/↓</span> <span foreground=\"{FG1}\">op</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">Enter</span> <span foreground=\"{FG1}\">run</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">p</span> <span foreground=\"{FG1}\">pause/resume</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">g</span> <span foreground=\"{FG1}\">logs</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">x</span> <span foreground=\"{FG1}\">stop</span>  \
             <span foreground=\"{FG_DIM}\">·</span>  \
             <span foreground=\"{GOLD}\">Esc</span> <span foreground=\"{FG1}\">close</span>"
        ))
        .build();
    footer_lbl.add_css_class("blade-footer-text");
    footer.append(&footer_lbl);
    root.append(&footer);

    window.set_child(Some(&root));

    let main_loop = MainLoop::new(None, false);
    let closed = Rc::new(Cell::new(false));
    let on_exit = Rc::new(on_exit);
    let poll_alive = Arc::new(AtomicBool::new(true));

    // Event & immediate poll-wake channels
    let (ev_tx, ev_rx) = mpsc::channel::<UiEvent>();
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    let close_app: Rc<dyn Fn()> = {
        let win = window.clone();
        let ml = main_loop.clone();
        let closed = closed.clone();
        let on_exit = on_exit.clone();
        let poll_alive = poll_alive.clone();
        let wake_tx = wake_tx.clone();
        Rc::new(move || {
            if closed.replace(true) {
                return;
            }
            poll_alive.store(false, Ordering::Relaxed);
            let _ = wake_tx.send(());
            on_exit();
            win.close();
            if ml.is_running() {
                ml.quit();
            }
        })
    };

    let pills_rc = Rc::new(pill_buttons);
    let rows_rc = Rc::new(action_rows);

    let show_toast: Rc<dyn Fn(&str, bool)> = {
        let toast_lbl = toast_lbl.clone();
        Rc::new(move |msg: &str, is_err: bool| {
            toast_lbl.set_text(msg);
            if is_err {
                toast_lbl.add_css_class("blade-toast-err");
            } else {
                toast_lbl.remove_css_class("blade-toast-err");
            }
            toast_lbl.set_visible(true);
        })
    };

    // Master UI refresh closure
    let refresh: Rc<dyn Fn()> = {
        let state = state.clone();
        let hw_badge = hw_badge.clone();
        let status_bar = status_bar.clone();
        let status_label = status_label.clone();
        let hero_box = hero_box.clone();
        let hero_hr_lbl = hero_hr_lbl.clone();
        let hero_sub_lbl = hero_sub_lbl.clone();
        let pause_btn = pause_btn.clone();
        let logs_btn = logs_btn.clone();
        let standby_logs_btn = standby_logs_btn.clone();
        let stop_btn = stop_btn.clone();
        let spark_lbl = spark_lbl.clone();
        let telemetry_sys_lbl = telemetry_sys_lbl.clone();
        let telemetry_pool_lbl = telemetry_pool_lbl.clone();
        let thread_rates_lbl = thread_rates_lbl.clone();
        let logs_box = logs_box.clone();
        let logs_text_lbl = logs_text_lbl.clone();
        let pills_rc = pills_rc.clone();
        let preview_top = preview_top.clone();
        let core_map_lbl = core_map_lbl.clone();
        let strategy_lbl = strategy_lbl.clone();
        let rows_rc = rows_rc.clone();
        let opt_no_isolate = opt_no_isolate.clone();
        let opt_keep_bt = opt_keep_bt.clone();
        let opt_theoretical = opt_theoretical.clone();

        Rc::new(move || {
            let st = state.borrow();
            let temp = if !st.status.temp_c.is_empty() && st.status.temp_c != "n/a" {
                st.status.temp_c.as_str()
            } else {
                st.info.temp_c.as_str()
            };

            hw_badge.set_markup(&format!(
                "<span foreground=\"{CYAN}\">{}P/{}T</span> \
                 <span foreground=\"{FG_DIM}\">·</span> \
                 <span foreground=\"{GOLD}\">{}MiB L3</span> \
                 <span foreground=\"{FG_DIM}\">·</span> \
                 <span foreground=\"{AMBER}\">{}°C</span> \
                 <span foreground=\"{FG_DIM}\">·</span> \
                 <span foreground=\"{FG1}\">{}</span>",
                st.info.phys_cores,
                st.info.logical_cpus,
                st.info.l3_mib,
                escape_pango(temp),
                escape_pango(&st.info.governor),
            ));

            // ── Active Hero Telemetry Card vs Standby Status Strip ──────────
            if st.status.active {
                status_bar.set_visible(false);
                hero_box.set_visible(true);
                hero_box.remove_css_class("blade-hero-paused");
                hero_box.remove_css_class("blade-hero-starting");
                hero_box.remove_css_class("blade-hero-bench");

                if st.status.mode == "mine" {
                    stop_btn.set_label("STOP [x]");
                    pause_btn.set_visible(true);
                    pause_btn.remove_css_class("blade-ctrl-btn-amber");

                    if st.status.paused {
                        hero_box.add_css_class("blade-hero-paused");
                        pause_btn.set_label("RESUME [p]");
                        pause_btn.add_css_class("blade-ctrl-btn-amber");
                        hero_hr_lbl.set_markup(&format!(
                            "<span foreground=\"{AMBER}\">⏸ PAUSED</span>  \
                             <span foreground=\"{FG1}\" size=\"small\">{}T [{}]</span>",
                            st.status.threads,
                            escape_pango(&st.status.tier),
                        ));
                    } else if st.status.state == "isolating" {
                        hero_box.add_css_class("blade-hero-starting");
                        pause_btn.set_label("PAUSE [p]");
                        hero_hr_lbl.set_markup(&format!(
                            "<span foreground=\"{CYAN}\">◌ ISOLATING SYSTEM</span>  \
                             <span foreground=\"{FG1}\" size=\"small\">{}T · preparing hugepages &amp; services...</span>",
                            st.status.threads,
                        ));
                    } else if st.status.hashrate_10s > 0.0 {
                        pause_btn.set_label("PAUSE [p]");
                        hero_hr_lbl.set_markup(&format!(
                            "<span foreground=\"{GREEN}\" size=\"small\">●</span>  \
                             <span foreground=\"{CYAN}\">{}</span>  \
                             <span foreground=\"{GOLD}\" size=\"small\">{}T</span> \
                             <span foreground=\"{FG1}\" size=\"small\">[{}] {}</span>",
                            escape_pango(&format_hashrate(st.status.hashrate_10s)),
                            st.status.threads,
                            escape_pango(&st.status.tier),
                            escape_pango(&st.status.affinity),
                        ));
                    } else {
                        hero_box.add_css_class("blade-hero-starting");
                        pause_btn.set_label("PAUSE [p]");
                        hero_hr_lbl.set_markup(&format!(
                            "<span foreground=\"{CYAN}\">◌ WARMING UP</span>  \
                             <span foreground=\"{GOLD}\" size=\"small\">{}T</span> \
                             <span foreground=\"{FG1}\" size=\"small\">building RandomX dataset (~10s for first 10s sample)</span>",
                            st.status.threads,
                        ));
                    }

                    // 10s / 60s / 15m / Peak summary line
                    hero_sub_lbl.set_markup(&format!(
                        "<span foreground=\"{FG1}\">10s</span> <span foreground=\"{CYAN}\" weight=\"bold\">{}</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">60s</span> <span foreground=\"{FG0}\">{}</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">15m</span> <span foreground=\"{FG0}\">{}</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">PEAK</span> <span foreground=\"{GOLD}\" weight=\"bold\">{}</span>",
                        escape_pango(&format_hashrate(st.status.hashrate_10s)),
                        escape_pango(&format_hashrate(st.status.hashrate_60s)),
                        escape_pango(&format_hashrate(st.status.hashrate_15m)),
                        escape_pango(&format_hashrate(st.status.hashrate_highest)),
                    ));

                    // Rolling Sparkline
                    let samples: Vec<f64> = st.hr_history.iter().copied().collect();
                    let spark = render_sparkline(&samples, SPARKLINE_WIDTH);
                    let spark_col = if st.status.paused { AMBER } else { CYAN };
                    let range_txt = if samples.len() >= 2 {
                        let lo = samples.iter().copied().fold(f64::INFINITY, f64::min);
                        let hi = samples.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        format!("  <span foreground=\"{FG_DIM}\">{lo:.0}..{hi:.0} H/s</span>")
                    } else {
                        format!("  <span foreground=\"{FG_DIM}\">collecting samples...</span>")
                    };
                    spark_lbl.set_visible(true);
                    spark_lbl.set_markup(&format!(
                        "<span foreground=\"{GOLD}\" size=\"small\" weight=\"bold\">TREND</span>  \
                         <span foreground=\"{spark_col}\">{spark}</span>{range_txt}"
                    ));

                    // System & Hardware Telemetry Strip
                    let msr_html = if st.status.msr {
                        format!("<span foreground=\"{GREEN}\" weight=\"bold\">ON</span>")
                    } else {
                        format!("<span foreground=\"{AMBER}\">OFF</span>")
                    };
                    let hp_html = if st.status.hugepages_total > 0 {
                        let hp_col = if st.status.hugepages_alloc >= st.status.hugepages_total {
                            GREEN
                        } else {
                            AMBER
                        };
                        format!(
                            "<span foreground=\"{hp_col}\">{}/{}</span>",
                            st.status.hugepages_alloc, st.status.hugepages_total
                        )
                    } else {
                        format!("<span foreground=\"{FG_DIM}\">n/a</span>")
                    };
                    telemetry_sys_lbl.set_visible(true);
                    telemetry_sys_lbl.set_markup(&format!(
                        "<span foreground=\"{GOLD}\">SYS</span>   \
                         <span foreground=\"{FG1}\">HP</span> {hp_html}  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">MSR</span> {msr_html}  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">TEMP</span> <span foreground=\"{AMBER}\">{}°C</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">UPTIME</span> <span foreground=\"{FG0}\">{}</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">PID</span> <span foreground=\"{FG_DIM}\">{}</span>",
                        escape_pango(temp),
                        format_uptime(st.status.uptime_sec),
                        st.status.pid,
                    ));

                    // Pool & Shares Strip
                    if !st.status.pool.is_empty() {
                        let rej_col = if st.status.shares_rejected > 0 { RED } else { FG1 };
                        telemetry_pool_lbl.set_visible(true);
                        telemetry_pool_lbl.set_markup(&format!(
                            "<span foreground=\"{GOLD}\">POOL</span>  \
                             <span foreground=\"{FG0}\">{}</span> \
                             <span foreground=\"{CYAN}\">({})</span>  \
                             <span foreground=\"{FG_DIM}\">·</span>  \
                             <span foreground=\"{FG1}\">SHARES</span> \
                             <span foreground=\"{GREEN}\" weight=\"bold\">{}</span><span foreground=\"{FG_DIM}\">/</span><span foreground=\"{rej_col}\">{}</span>  \
                             <span foreground=\"{FG_DIM}\">·</span>  \
                             <span foreground=\"{FG1}\">DIFF</span> <span foreground=\"{FG0}\">{}</span>  \
                             <span foreground=\"{FG_DIM}\">·</span>  \
                             <span foreground=\"{FG1}\">PING</span> <span foreground=\"{FG0}\">{}ms</span>",
                            escape_pango(&st.status.pool),
                            escape_pango(&st.status.algo),
                            st.status.shares_accepted,
                            st.status.shares_rejected,
                            escape_pango(&format_diff(st.status.diff)),
                            st.status.ping_ms,
                        ));
                    } else {
                        telemetry_pool_lbl.set_visible(false);
                    }

                    // Per-thread live hashrate grid
                    if !st.status.thread_rates.is_empty() {
                        thread_rates_lbl.set_visible(true);
                        thread_rates_lbl
                            .set_markup(&render_thread_rates_pango(&st.status.thread_rates));
                    } else {
                        thread_rates_lbl.set_visible(false);
                    }
                } else {
                    // Benchmark or Sweep active
                    hero_box.add_css_class("blade-hero-bench");
                    pause_btn.set_visible(false);
                    stop_btn.set_label("ABORT [x]");
                    spark_lbl.set_visible(false);
                    telemetry_pool_lbl.set_visible(false);
                    thread_rates_lbl.set_visible(false);

                    let tail = if st.status.log_tail.is_empty() {
                        format!("{} in progress...", st.status.mode)
                    } else {
                        st.status.log_tail.clone()
                    };
                    hero_hr_lbl.set_markup(&format!(
                        "<span foreground=\"{GOLD}\">◌ {}</span>  \
                         <span foreground=\"{FG1}\" size=\"small\">{}</span>",
                        escape_pango(&st.status.mode.to_uppercase()),
                        format_uptime(st.status.uptime_sec),
                    ));
                    hero_sub_lbl.set_markup(&format!(
                        "<span foreground=\"{FG0}\">{}</span>",
                        escape_pango(&tail),
                    ));
                    telemetry_sys_lbl.set_visible(true);
                    telemetry_sys_lbl.set_markup(&format!(
                        "<span foreground=\"{GOLD}\">SYS</span>   \
                         <span foreground=\"{FG1}\">TEMP</span> <span foreground=\"{AMBER}\">{}°C</span>  \
                         <span foreground=\"{FG_DIM}\">·</span>  \
                         <span foreground=\"{FG1}\">UPTIME</span> <span foreground=\"{FG0}\">{}</span>",
                        escape_pango(temp),
                        format_uptime(st.status.uptime_sec),
                    ));
                }
            } else {
                hero_box.set_visible(false);
                status_bar.set_visible(true);
                status_bar.remove_css_class("blade-status-warn");
                if st.status.pending_restore {
                    status_bar.add_css_class("blade-status-warn");
                    status_label.set_markup(&format!(
                        "<span foreground=\"{AMBER}\" weight=\"bold\">! PENDING RESTORE</span>  \
                         <span foreground=\"{FG1}\">Unrestored systemd/hugepages ledger detected — select RSTR to clean up</span>"
                    ));
                } else {
                    let unit_count = st.info.interfering_units.len();
                    let preview = if unit_count > 0 {
                        let names: Vec<&str> = st
                            .info
                            .interfering_units
                            .iter()
                            .take(3)
                            .map(String::as_str)
                            .collect();
                        let extra = if unit_count > 3 {
                            format!(" +{}", unit_count - 3)
                        } else {
                            String::new()
                        };
                        format!(" ({}{})", names.join(", "), extra)
                    } else {
                        String::new()
                    };
                    status_label.set_markup(&format!(
                        "<span foreground=\"{FG1}\">○ STANDBY</span>  \
                         <span foreground=\"{FG1}\">{} interfering unit(s) guarded{}</span>",
                        unit_count,
                        escape_pango(&preview),
                    ));
                }
            }

            // ── Collapsible Live Log Drawer ─────────────────────────────────
            let show_logs = st.logs_visible();
            logs_box.set_visible(show_logs);
            let logs_btn_label = if show_logs { "HIDE LOGS [g]" } else { "LOGS [g]" };
            logs_btn.set_label(logs_btn_label);
            standby_logs_btn.set_label(logs_btn_label);
            if show_logs {
                let lines: Vec<String> = st
                    .status
                    .xmrig_log_lines
                    .iter()
                    .rev()
                    .take(8)
                    .rev()
                    .map(|l| {
                        let trimmed: String = l.chars().take(110).collect();
                        escape_pango(&trimmed)
                    })
                    .collect();
                if lines.is_empty() {
                    logs_text_lbl.set_markup(&format!(
                        "<span foreground=\"{FG_DIM}\">(waiting for log output...)</span>"
                    ));
                } else {
                    logs_text_lbl.set_markup(&lines.join("\n"));
                }
            }

            // ── Thread pills ────────────────────────────────────────────────
            let running_threads = if st.status.active && st.status.mode == "mine" {
                Some(st.status.threads)
            } else {
                None
            };
            for (n, btn) in pills_rc.iter() {
                if *n == st.selected_threads {
                    btn.add_css_class("blade-pill-selected");
                } else {
                    btn.remove_css_class("blade-pill-selected");
                }
                if running_threads == Some(*n) {
                    btn.add_css_class("blade-pill-running");
                } else {
                    btn.remove_css_class("blade-pill-running");
                }
            }

            // ── Profile preview & core map ──────────────────────────────────
            if let Some(prof) = st.current_profile() {
                let tier_color = match prof.tier.as_str() {
                    "PEAK-RANDOMX" => GOLD,
                    "PURE-PHYSICAL" => CYAN,
                    "OVER-L3-SATURATED" => AMBER,
                    _ => FG0,
                };
                preview_top.set_markup(&format!(
                    "<span foreground=\"{tier_color}\" weight=\"bold\">{}T · {}</span>  \
                     <span foreground=\"{FG_DIM}\">|</span>  \
                     <span foreground=\"{FG1}\">mask</span> <span foreground=\"{CYAN}\" weight=\"bold\">{}</span>  \
                     <span foreground=\"{FG_DIM}\">|</span>  \
                     <span foreground=\"{FG1}\">prio={} nice={} 1gb={} no-yield={}</span>",
                    prof.threads,
                    escape_pango(&prof.tier),
                    escape_pango(&prof.affinity),
                    prof.priority,
                    prof.nice,
                    if prof.use_1gb { "on" } else { "off" },
                    if prof.no_yield { "on" } else { "off" },
                ));

                core_map_lbl.set_markup(&render_core_map_pango(
                    &st.info.core_primaries,
                    &st.info.core_siblings,
                    &prof.cpus,
                ));

                strategy_lbl.set_markup(&format!(
                    "<span foreground=\"{FG1}\">{}</span>  <span foreground=\"{FG_DIM}\">·</span>  \
                     <span foreground=\"{GOLD}\">source:</span> <span foreground=\"{FG1}\">{}</span>",
                    escape_pango(&prof.strategy_note),
                    escape_pango(&prof.source),
                ));
            }

            // ── Operation rows ──────────────────────────────────────────────
            let n = st.selected_threads;
            let max_t = st.info.logical_cpus;
            for (idx, kind) in ACTIONS.iter().enumerate() {
                let row = &rows_rc[idx];
                let (tag, tag_col, title, desc) = match kind {
                    ActionKind::StartMine => {
                        if st.status.active && st.status.mode == "mine" {
                            if st.status.threads != n {
                                (
                                    "SWCH",
                                    GOLD,
                                    format!("Switch live miner: {}T → {n}T", st.status.threads),
                                    "restarts cleanly with new affinity · stays open".to_string(),
                                )
                            } else {
                                (
                                    "RSTR",
                                    GOLD,
                                    format!("Restart XMRig ({n}T)"),
                                    "re-applies tuning & restarts background miner".to_string(),
                                )
                            }
                        } else {
                            (
                                "MINE",
                                GOLD,
                                format!("Start XMRig ({n}T) in background"),
                                "isolates services · live hashrate streams here & bar".to_string(),
                            )
                        }
                    }
                    ActionKind::BenchBg => (
                        "BNCH",
                        CYAN,
                        format!("Benchmark {n}T CPU offset layouts"),
                        "background · saves measured winner".to_string(),
                    ),
                    ActionKind::SweepBg => (
                        "SWP ",
                        CYAN,
                        format!("Full Thread Sweep (4T..{max_t}T)"),
                        "background · H/s, Watts & °C curve".to_string(),
                    ),
                    ActionKind::CopyCmd => (
                        "COPY",
                        AMBER,
                        format!("Generate & copy {n}T command"),
                        "Wayland clipboard · instant · no sudo".to_string(),
                    ),
                    ActionKind::StopOrRestore => {
                        if st.status.active {
                            (
                                "STOP",
                                RED,
                                format!("Stop active {} session", st.status.mode),
                                "SIGTERM XMRig · restores systemd & hugepages".to_string(),
                            )
                        } else {
                            (
                                "RSTR",
                                if st.status.pending_restore { AMBER } else { FG1 },
                                "Restore systemd services & hugepages".to_string(),
                                if st.status.pending_restore {
                                    "pending ledger found".to_string()
                                } else {
                                    "manual recovery from saved ledger".to_string()
                                },
                            )
                        }
                    }
                };

                row.tag.set_markup(&format!(
                    "<span foreground=\"{tag_col}\">{tag}</span>"
                ));
                row.title.set_text(&title);
                row.desc.set_text(&desc);

                if idx == st.selected_action {
                    row.container.add_css_class("blade-row-selected");
                } else {
                    row.container.remove_css_class("blade-row-selected");
                }
            }

            // ── Toggle buttons ──────────────────────────────────────────────
            sync_toggle_btn(&opt_no_isolate, "--no-isolate", st.opts.no_isolate);
            sync_toggle_btn(&opt_keep_bt, "--keep-bt", st.opts.keep_bt);
            sync_toggle_btn(&opt_theoretical, "--theoretical", st.opts.theoretical);
        })
    };

    // Pause / Resume helper (runs off UI thread, no sudo!)
    let trigger_pause_toggle: Rc<dyn Fn()> = {
        let state = state.clone();
        let show_toast = show_toast.clone();
        let ev_tx = ev_tx.clone();
        let wake_tx = wake_tx.clone();
        Rc::new(move || {
            let (active, mode) = {
                let st = state.borrow();
                (st.status.active, st.status.mode.clone())
            };
            if !active || mode != "mine" {
                show_toast("No active miner to pause/resume", true);
                return;
            }
            show_toast("◌ Sending pause/resume to XMRig...", false);
            let ev_tx = ev_tx.clone();
            let wake_tx = wake_tx.clone();
            std::thread::spawn(move || {
                match backend::toggle_pause() {
                    Ok(msg) => {
                        let clean = if msg.is_empty() {
                            "✓ Toggled miner pause state".to_string()
                        } else {
                            msg
                        };
                        let _ = ev_tx.send(UiEvent::Toast(clean, false));
                    }
                    Err(err) => {
                        let _ = ev_tx.send(UiEvent::Toast(format!("✗ {err}"), true));
                    }
                }
                let _ = wake_tx.send(());
            });
        })
    };

    // Toggle Logs drawer helper
    let toggle_logs: Rc<dyn Fn()> = {
        let state = state.clone();
        let refresh = refresh.clone();
        Rc::new(move || {
            {
                let mut st = state.borrow_mut();
                let cur = st.logs_visible();
                st.logs_user_override = Some(!cur);
            }
            refresh();
        })
    };

    // Execute an action (stays open so the manager shows live progress & hashrate!)
    let trigger_action: Rc<dyn Fn(ActionKind)> = {
        let state = state.clone();
        let show_toast = show_toast.clone();
        let wake_tx = wake_tx.clone();

        Rc::new(move |kind: ActionKind| {
            let (n, opts, active) = {
                let st = state.borrow();
                (st.selected_threads, st.opts.clone(), st.status.active)
            };

            match kind {
                ActionKind::CopyCmd => match backend::run_gen_copy(n, &opts) {
                    Ok(()) => {
                        let st = state.borrow();
                        let mask = st
                            .current_profile()
                            .map(|p| p.affinity.as_str())
                            .unwrap_or("");
                        show_toast(
                            &format!("✓ Copied {n}T ({mask}) optimal XMRig command to clipboard"),
                            false,
                        );
                    }
                    Err(err) => show_toast(&format!("✗ Copy failed: {err}"), true),
                },
                ActionKind::StartMine => {
                    match backend::spawn_detached(&["--start".to_string(), n.to_string()], &opts) {
                        Ok(()) => {
                            show_toast(
                                &format!("◌ Launching {n}T miner in background (authorize sudo if prompted)..."),
                                false,
                            );
                            let _ = wake_tx.send(());
                        }
                        Err(err) => show_toast(&format!("✗ Launch failed: {err}"), true),
                    }
                }
                ActionKind::BenchBg => {
                    match backend::spawn_detached(&["--bench-bg".to_string(), n.to_string()], &opts)
                    {
                        Ok(()) => {
                            show_toast(
                                &format!("◌ Starting {n}T benchmark in background (authorize sudo if prompted)..."),
                                false,
                            );
                            let _ = wake_tx.send(());
                        }
                        Err(err) => show_toast(&format!("✗ Benchmark failed: {err}"), true),
                    }
                }
                ActionKind::SweepBg => {
                    match backend::spawn_detached(&["--sweep-bg".to_string()], &opts) {
                        Ok(()) => {
                            show_toast(
                                "◌ Starting full thread sweep in background (authorize sudo if prompted)...",
                                false,
                            );
                            let _ = wake_tx.send(());
                        }
                        Err(err) => show_toast(&format!("✗ Sweep failed: {err}"), true),
                    }
                }
                ActionKind::StopOrRestore => {
                    let flag = if active { "--stop" } else { "--restore" };
                    let msg = if active {
                        "◌ Stopping active session & restoring systemd/hugepages..."
                    } else {
                        "◌ Restoring systemd services & hugepages from ledger..."
                    };
                    match backend::spawn_detached(&[flag.to_string()], &opts) {
                        Ok(()) => {
                            show_toast(msg, false);
                            let _ = wake_tx.send(());
                        }
                        Err(err) => show_toast(&format!("✗ Failed: {err}"), true),
                    }
                }
            }
        })
    };

    // Wire header close button
    {
        let close_app = close_app.clone();
        close_btn.connect_clicked(move |_| close_app());
    }

    // Wire hero & standby buttons
    {
        let trigger_pause_toggle = trigger_pause_toggle.clone();
        pause_btn.connect_clicked(move |_| trigger_pause_toggle());
    }
    {
        let toggle_logs = toggle_logs.clone();
        logs_btn.connect_clicked(move |_| toggle_logs());
    }
    {
        let toggle_logs = toggle_logs.clone();
        standby_logs_btn.connect_clicked(move |_| toggle_logs());
    }
    {
        let trigger_action = trigger_action.clone();
        stop_btn.connect_clicked(move |_| {
            trigger_action(ActionKind::StopOrRestore);
        });
    }

    // Wire thread step & pill buttons
    {
        let state = state.clone();
        let refresh = refresh.clone();
        minus_btn.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                if st.selected_threads > 1 {
                    st.selected_threads -= 1;
                }
            }
            refresh();
        });
    }
    {
        let state = state.clone();
        let refresh = refresh.clone();
        plus_btn.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                if st.selected_threads < st.info.logical_cpus {
                    st.selected_threads += 1;
                }
            }
            refresh();
        });
    }
    for (n, btn) in pills_rc.iter() {
        let n = *n;
        let state = state.clone();
        let refresh = refresh.clone();
        btn.connect_clicked(move |_| {
            state.borrow_mut().selected_threads = n;
            refresh();
        });
    }

    // Wire action row clicks
    for (idx, row) in rows_rc.iter().enumerate() {
        let click = GestureClick::new();
        let state = state.clone();
        let refresh = refresh.clone();
        let trigger_action = trigger_action.clone();
        click.connect_released(move |_, _, _, _| {
            state.borrow_mut().selected_action = idx;
            refresh();
            trigger_action(ACTIONS[idx]);
        });
        row.container.add_controller(click);
    }

    // Wire flag toggles
    {
        let state = state.clone();
        let refresh = refresh.clone();
        opt_no_isolate.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.opts.no_isolate = !st.opts.no_isolate;
            }
            refresh();
        });
    }
    {
        let state = state.clone();
        let refresh = refresh.clone();
        opt_keep_bt.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.opts.keep_bt = !st.opts.keep_bt;
            }
            refresh();
        });
    }
    {
        let state = state.clone();
        let refresh = refresh.clone();
        opt_theoretical.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.opts.theoretical = !st.opts.theoretical;
            }
            refresh();
        });
    }

    // Keyboard navigation
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(PropagationPhase::Capture);
    {
        let state = state.clone();
        let refresh = refresh.clone();
        let trigger_action = trigger_action.clone();
        let trigger_pause_toggle = trigger_pause_toggle.clone();
        let toggle_logs = toggle_logs.clone();
        let close_app = close_app.clone();

        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            match key {
                Key::Escape | Key::q | Key::Q => {
                    close_app();
                    return glib::Propagation::Stop;
                }
                Key::Left | Key::h => {
                    {
                        let mut st = state.borrow_mut();
                        st.digit_buf.clear();
                        if st.selected_threads > 1 {
                            st.selected_threads -= 1;
                        }
                    }
                    refresh();
                    return glib::Propagation::Stop;
                }
                Key::Right | Key::l => {
                    {
                        let mut st = state.borrow_mut();
                        st.digit_buf.clear();
                        if st.selected_threads < st.info.logical_cpus {
                            st.selected_threads += 1;
                        }
                    }
                    refresh();
                    return glib::Propagation::Stop;
                }
                Key::Up | Key::k => {
                    {
                        let mut st = state.borrow_mut();
                        st.selected_action = if st.selected_action == 0 {
                            ACTIONS.len() - 1
                        } else {
                            st.selected_action - 1
                        };
                    }
                    refresh();
                    return glib::Propagation::Stop;
                }
                Key::Down | Key::j => {
                    {
                        let mut st = state.borrow_mut();
                        st.selected_action = (st.selected_action + 1) % ACTIONS.len();
                    }
                    refresh();
                    return glib::Propagation::Stop;
                }
                Key::Return | Key::KP_Enter => {
                    let idx = state.borrow().selected_action;
                    trigger_action(ACTIONS[idx]);
                    return glib::Propagation::Stop;
                }
                Key::p | Key::P => {
                    trigger_pause_toggle();
                    return glib::Propagation::Stop;
                }
                Key::g | Key::G => {
                    toggle_logs();
                    return glib::Propagation::Stop;
                }
                Key::x | Key::X => {
                    let active = state.borrow().status.active;
                    if active {
                        trigger_action(ActionKind::StopOrRestore);
                    }
                    return glib::Propagation::Stop;
                }
                _ => {
                    // Direct 1- or 2-digit thread number entry (e.g. '7', or '1'+'2' for 12)
                    if let Some(ch) = key.to_unicode() {
                        if ch.is_ascii_digit() {
                            let mut changed = false;
                            {
                                let mut st = state.borrow_mut();
                                let now = Instant::now();
                                let fresh = st
                                    .digit_ts
                                    .map(|t| now.duration_since(t) > Duration::from_millis(650))
                                    .unwrap_or(true);
                                if fresh {
                                    st.digit_buf.clear();
                                }
                                st.digit_ts = Some(now);
                                let candidate = format!("{}{}", st.digit_buf, ch);
                                if let Ok(val) = candidate.parse::<usize>() {
                                    if val >= 1 && val <= st.info.logical_cpus {
                                        st.digit_buf = candidate;
                                        st.selected_threads = val;
                                        changed = true;
                                    } else if let Some(single) = ch.to_digit(10) {
                                        let v = single as usize;
                                        if v >= 1 && v <= st.info.logical_cpus {
                                            st.digit_buf = ch.to_string();
                                            st.selected_threads = v;
                                            changed = true;
                                        }
                                    }
                                }
                            }
                            if changed {
                                refresh();
                            }
                            return glib::Propagation::Stop;
                        }
                    }
                }
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key_ctrl);

    // Background non-blocking status poller (1.0s cadence + immediate wake on actions)
    if used_cache {
        let poll_alive = poll_alive.clone();
        let ev_tx = ev_tx.clone();
        std::thread::spawn(move || {
            if let Ok(fresh) = backend::load_info() {
                if poll_alive.load(Ordering::Relaxed) {
                    let _ = ev_tx.send(UiEvent::Info(fresh));
                }
            }
        });
    }

    {
        let poll_alive = poll_alive.clone();
        let ev_tx = ev_tx.clone();
        std::thread::spawn(move || {
            while poll_alive.load(Ordering::Relaxed) {
                let _ = wake_rx.recv_timeout(Duration::from_millis(1000));
                while wake_rx.try_recv().is_ok() {}
                if !poll_alive.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(st) = backend::load_status() {
                    if ev_tx.send(UiEvent::Status(st)).is_err() {
                        break;
                    }
                }
            }
        });
    }

    {
        let state = state.clone();
        let refresh = refresh.clone();
        let show_toast = show_toast.clone();
        let closed = closed.clone();
        let cpu_model_lbl = cpu_model_lbl.clone();
        glib::timeout_add_local(Duration::from_millis(200), move || {
            if closed.get() {
                return glib::ControlFlow::Break;
            }
            let mut latest_info: Option<BladeInfo> = None;
            let mut latest_status: Option<DaemonStatus> = None;
            let mut latest_toast: Option<(String, bool)> = None;
            while let Ok(ev) = ev_rx.try_recv() {
                match ev {
                    UiEvent::Info(i) => latest_info = Some(i),
                    UiEvent::Status(s) => latest_status = Some(s),
                    UiEvent::Toast(msg, is_err) => latest_toast = Some((msg, is_err)),
                }
            }
            if let Some((msg, is_err)) = latest_toast {
                show_toast(&msg, is_err);
            }
            let mut needs_refresh = false;
            if let Some(new_info) = latest_info {
                cpu_model_lbl.set_markup(&format!(
                    "<span foreground=\"{FG1}\">{}</span>",
                    escape_pango(&new_info.cpu_model)
                ));
                {
                    let mut st = state.borrow_mut();
                    let max_t = new_info.logical_cpus.max(1);
                    st.selected_threads = st.selected_threads.clamp(1, max_t);
                    st.info = new_info;
                }
                needs_refresh = true;
            }
            if let Some(new_status) = latest_status {
                state.borrow_mut().ingest_status(new_status);
                needs_refresh = true;
            }
            if needs_refresh {
                refresh();
            }
            glib::ControlFlow::Continue
        });
    }

    {
        let close_app = close_app.clone();
        window.connect_close_request(move |_| {
            close_app();
            glib::Propagation::Proceed
        });
    }

    refresh();
    window.present();
    main_loop.run();

    Ok(())
}

fn sync_toggle_btn(btn: &Button, flag: &str, enabled: bool) {
    if enabled {
        btn.set_label(&format!("[×] {flag}"));
        btn.add_css_class("blade-opt-toggle-on");
    } else {
        btn.set_label(&format!("[ ] {flag}"));
        btn.remove_css_class("blade-opt-toggle-on");
    }
}

fn render_thread_rates_pango(rates: &[ThreadRate]) -> String {
    let mut out = format!("<span foreground=\"{GOLD}\" weight=\"bold\">WORKERS</span>  ");
    for (idx, tr) in rates.iter().enumerate() {
        let cpu_tag = if tr.affinity >= 0 {
            format!("C{:02}", tr.affinity)
        } else {
            "auto".to_string()
        };
        let hr = if tr.hr_10s > 0.0 {
            tr.hr_10s
        } else {
            tr.hr_60s
        };
        let hr_str = if hr > 0.0 {
            format!("{hr:5.1}")
        } else {
            "  n/a".to_string()
        };
        let hr_col = if hr > 0.0 { CYAN } else { FG_DIM };
        if idx > 0 {
            out.push_str("  ");
        }
        out.push_str(&format!(
            "<span foreground=\"{FG1}\">T{idx}</span><span foreground=\"{FG_DIM}\">[{cpu_tag}]</span> <span foreground=\"{hr_col}\" weight=\"bold\">{hr_str}</span>"
        ));
    }
    out
}

fn render_core_map_pango(primaries: &[usize], siblings: &[i32], active_cpus: &[usize]) -> String {
    let active: HashSet<usize> = active_cpus.iter().copied().collect();
    let mut out = format!("<span foreground=\"{GOLD}\" weight=\"bold\">CORES</span>  ");
    for (idx, &p) in primaries.iter().enumerate() {
        let p_cell = if active.contains(&p) {
            format!("<span foreground=\"{CYAN}\" weight=\"bold\">█P{p:02}</span>")
        } else {
            format!("<span foreground=\"{FG_DIM}\">░P{p:02}</span>")
        };
        let sib = siblings.get(idx).copied().unwrap_or(-1);
        if sib >= 0 {
            let s = sib as usize;
            let s_cell = if active.contains(&s) {
                format!("<span foreground=\"{GOLD}\" weight=\"bold\">▓S{s:02}</span>")
            } else {
                format!("<span foreground=\"{FG_DIM}\">·S{s:02}</span>")
            };
            out.push_str(&format!(
                "<span foreground=\"{FG1}\">[</span>{p_cell}<span foreground=\"{FG_DIM}\">|</span>{s_cell}<span foreground=\"{FG1}\">]</span> "
            ));
        } else {
            out.push_str(&format!(
                "<span foreground=\"{FG1}\">[</span>{p_cell}<span foreground=\"{FG1}\">]</span> "
            ));
        }
    }
    out
}

fn apply_css(window: &Window) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&theme::css());
    let display = gtk4::prelude::WidgetExt::display(window);
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
