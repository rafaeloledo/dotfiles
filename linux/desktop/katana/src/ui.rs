use crate::exec::{self, TerminalOptions};
use crate::fuzzy::{
    accept_next_word, best_ghost_completion, escape_pango, ghost_suffix, highlight_pango,
    rank_candidates, MatchResult,
};
use crate::history::{self, Candidate, HoldMode, ScriptMeta, SourceKind};
use crate::theme::{self, AMBER, CYAN, FG1, FG_GHOST, GOLD, WINDOW_WIDTH_PX};
use anyhow::{Context, Result};
use gtk4::gdk::{Key, ModifierType};
use gtk4::glib::MainLoop;
use gtk4::pango::EllipsizeMode;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Entry, EventControllerKey, GestureClick, Label, Orientation, Overlay,
    PropagationPhase, Window,
};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const MAX_VISIBLE_ROWS: usize = 8;
const MAX_GHOST_PREFIX_CHARS: usize = 52;

struct RowWidget {
    container: GtkBox,
    tag: Label,
    cmd: Label,
    hint: Label,
}

struct AppState {
    candidates: Vec<Candidate>,
    script_meta: HashMap<String, ScriptMeta>,
    matches: Vec<MatchResult>,
    matched_total: usize,
    selected: Option<usize>,
    current_ghost: Option<String>,
    suppress_change: bool,
}

pub fn run(on_exit: impl Fn() + 'static) -> Result<()> {
    gtk4::init().context("initialize GTK4")?;
    if !gtk4_layer_shell::is_supported() {
        anyhow::bail!("gtk4-layer-shell is not supported on this Wayland compositor");
    }

    let catalog = history::load_all_candidates();
    let total_candidates = catalog.candidates.len();

    let window = Window::builder()
        .title("KATANA")
        .default_width(WINDOW_WIDTH_PX)
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("katana-window");

    window.init_layer_shell();
    window.set_namespace(Some("katana"));
    window.set_layer(Layer::Overlay);
    // No edges anchored -> Wayland wlr-layer-shell centers the surface on the active monitor.
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(0);

    apply_css(&window);

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("katana-root");

    // 1. HUD Header
    let header = GtkBox::new(Orientation::Horizontal, 8);
    header.add_css_class("katana-header");

    let hud_tag = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\" weight=\"bold\">◈</span>  \
             <span foreground=\"#dcdce8\" weight=\"bold\">YORHA</span> \
             <span foreground=\"{FG1}\">// KATANA</span>"
        ))
        .build();
    hud_tag.add_css_class("katana-hud-tag");

    let counter = Label::builder()
        .use_markup(true)
        .halign(Align::End)
        .build();
    counter.add_css_class("katana-counter");

    header.append(&hud_tag);
    header.append(&counter);
    root.append(&header);

    // 2. Input Bar (Badge + Chevron + Entry with inline ghost-text overlay)
    let inputbar = GtkBox::new(Orientation::Horizontal, 0);
    inputbar.add_css_class("katana-inputbar");

    let badge = Label::new(Some("EXEC"));
    badge.add_css_class("katana-badge");

    let chevron = Label::new(Some("›"));
    chevron.add_css_class("katana-chevron");

    let entry = Entry::builder()
        .hexpand(true)
        .has_frame(false)
        .placeholder_text("Execute in Fish (background)...")
        .build();
    entry.add_css_class("katana-entry");

    let ghost_label = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .valign(Align::Center)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(EllipsizeMode::End)
        .can_focus(false)
        .can_target(false)
        .build();
    ghost_label.add_css_class("katana-ghost");

    let entry_overlay = Overlay::new();
    entry_overlay.set_hexpand(true);
    entry_overlay.set_child(Some(&entry));
    entry_overlay.add_overlay(&ghost_label);
    entry_overlay.set_measure_overlay(&ghost_label, false);

    inputbar.append(&badge);
    inputbar.append(&chevron);
    inputbar.append(&entry_overlay);
    root.append(&inputbar);

    // 3. Suggestions List (pre-allocated rows for zero per-keystroke allocation)
    let list_box = GtkBox::new(Orientation::Vertical, 0);
    list_box.add_css_class("katana-list");

    let mut rows: Vec<RowWidget> = Vec::with_capacity(MAX_VISIBLE_ROWS);
    for _ in 0..MAX_VISIBLE_ROWS {
        let container = GtkBox::new(Orientation::Horizontal, 0);
        container.add_css_class("katana-row");

        let tag = Label::builder()
            .use_markup(true)
            .halign(Align::Start)
            .width_chars(4)
            .build();
        tag.add_css_class("katana-row-tag");

        let cmd = Label::builder()
            .use_markup(true)
            .halign(Align::Start)
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        cmd.add_css_class("katana-row-cmd");

        let hint = Label::builder()
            .use_markup(true)
            .halign(Align::End)
            .build();
        hint.add_css_class("katana-row-hint");

        container.append(&tag);
        container.append(&cmd);
        container.append(&hint);
        list_box.append(&container);

        rows.push(RowWidget {
            container,
            tag,
            cmd,
            hint,
        });
    }

    let empty_label = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .label(format!(
            "<span foreground=\"{FG1}\">No history match — press </span>\
             <span foreground=\"{GOLD}\" weight=\"bold\">⏎</span>\
             <span foreground=\"{FG1}\"> to execute directly in Fish</span>"
        ))
        .visible(false)
        .build();
    empty_label.add_css_class("katana-empty");
    list_box.append(&empty_label);

    root.append(&list_box);

    // 4. Footer Keybind Legend
    let footer = GtkBox::new(Orientation::Horizontal, 0);
    footer.add_css_class("katana-footer");
    let footer_text = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\" weight=\"bold\">⏎</span> run  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{CYAN}\" weight=\"bold\">⇧⏎</span> ghostty  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{GOLD}\" weight=\"bold\">⇥/→</span> complete  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{GOLD}\" weight=\"bold\">⌃→</span> word  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{GOLD}\" weight=\"bold\">↑↓</span> select  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{FG1}\">esc close</span>"
        ))
        .build();
    footer_text.add_css_class("katana-footer-text");
    footer.append(&footer_text);
    root.append(&footer);

    window.set_child(Some(&root));

    let state = Rc::new(RefCell::new(AppState {
        candidates: catalog.candidates,
        script_meta: catalog.script_meta,
        matches: Vec::new(),
        matched_total: total_candidates,
        selected: None,
        current_ghost: None,
        suppress_change: false,
    }));
    let rows = Rc::new(rows);
    let dispatched = Rc::new(Cell::new(false));
    let closed = Rc::new(Cell::new(false));
    let main_loop = MainLoop::new(None, false);
    let on_exit: Rc<dyn Fn()> = Rc::new(on_exit);

    // Ensure Katana always removes its PID file and exits the GLib main loop on close.
    // Relying solely on `window.connect_destroy` leaks the process because controllers
    // attached to `window` hold strong clones of `window`, preventing refcount from reaching 0.
    let close_app: Rc<dyn Fn(bool)> = {
        let window = window.clone();
        let main_loop = main_loop.clone();
        let closed = closed.clone();
        let on_exit = on_exit.clone();
        Rc::new(move |call_close: bool| {
            if closed.replace(true) {
                return;
            }
            window.set_visible(false);
            on_exit();
            if call_close {
                window.close();
            }
            if main_loop.is_running() {
                main_loop.quit();
            }
        })
    };

    // Helper: re-render rows, counter, and inline ghost text.
    let render_ghost: Rc<dyn Fn()> = {
        let state = state.clone();
        let entry = entry.clone();
        let ghost_label = ghost_label.clone();
        Rc::new(move || {
            let text = entry.text();
            let text_str = text.as_str();
            let st = state.borrow();
            let char_len = text_str.chars().count();
            let cursor_at_end = entry.position() as usize == char_len;
            let has_selection = entry.selection_bounds().is_some();

            if st.selected.is_some()
                || text_str.is_empty()
                || !cursor_at_end
                || has_selection
                || char_len > MAX_GHOST_PREFIX_CHARS
            {
                ghost_label.set_visible(false);
                return;
            }

            if let Some(full) = st.current_ghost.as_deref() {
                if let Some(suffix) = ghost_suffix(text_str, full) {
                    let markup = format!(
                        "<span alpha=\"1\">{}</span><span foreground=\"{FG_GHOST}\">{}</span>",
                        escape_pango(text_str),
                        escape_pango(suffix)
                    );
                    ghost_label.set_markup(&markup);
                    ghost_label.set_visible(true);
                    return;
                }
            }
            ghost_label.set_visible(false);
        })
    };

    let render_list: Rc<dyn Fn()> = {
        let state = state.clone();
        let rows = rows.clone();
        let counter = counter.clone();
        let empty_label = empty_label.clone();
        let badge = badge.clone();
        let entry = entry.clone();
        Rc::new(move || {
            let st = state.borrow();
            let matched_total = st.matched_total;
            counter.set_markup(&format!(
                "<span foreground=\"{CYAN}\">{matched_total}</span>\
                 <span foreground=\"{FG1}\">/{total_candidates}</span>"
            ));

            // Update inputbar EXEC / TTY badge based on active command target.
            let active_cmd = if let Some(sel) = st.selected {
                st.matches
                    .get(sel)
                    .map(|m| st.candidates[m.candidate_idx].command.as_str())
                    .unwrap_or("")
            } else {
                ""
            };
            let entry_owned = entry.text().to_string();
            let check_cmd = if active_cmd.is_empty() {
                entry_owned.as_str()
            } else {
                active_cmd
            };
            let active_is_tty = history::resolve_command_meta(check_cmd, &st.script_meta)
                .map(|m| m.terminal)
                .unwrap_or(false);
            if active_is_tty {
                badge.set_text("TTY");
                badge.add_css_class("katana-badge-tty");
            } else {
                badge.set_text("EXEC");
                badge.remove_css_class("katana-badge-tty");
            }

            let has_matches = !st.matches.is_empty();
            empty_label.set_visible(!has_matches);

            for (i, row) in rows.iter().enumerate() {
                if let Some(m) = st.matches.get(i) {
                    let cand = &st.candidates[m.candidate_idx];
                    let is_tty_row = cand.kind == SourceKind::TerminalScript
                        || history::resolve_command_meta(&cand.command, &st.script_meta)
                            .map(|meta| meta.terminal)
                            .unwrap_or(false);
                    let tag_color = match cand.kind {
                        SourceKind::History => GOLD,
                        SourceKind::TerminalScript => CYAN,
                        SourceKind::Script => CYAN,
                        SourceKind::Alias => AMBER,
                        SourceKind::Binary => FG1,
                    };
                    row.tag.set_markup(&format!(
                        "<span foreground=\"{tag_color}\">{}</span>",
                        cand.kind.tag()
                    ));
                    row.cmd
                        .set_markup(&highlight_pango(&cand.command, &m.matched_chars));

                    let is_selected = st.selected == Some(i);
                    if is_selected {
                        row.container.add_css_class("katana-row-selected");
                        row.container.remove_css_class("katana-row-top-hint");
                        if is_tty_row {
                            row.hint.set_markup(&format!(
                                "<span foreground=\"{CYAN}\" weight=\"bold\">TTY ⏎</span>"
                            ));
                        } else {
                            row.hint
                                .set_markup(&format!("<span foreground=\"{GOLD}\">⏎</span>"));
                        }
                    } else {
                        row.container.remove_css_class("katana-row-selected");
                        if i == 0 && st.selected.is_none() {
                            row.container.add_css_class("katana-row-top-hint");
                            if is_tty_row {
                                row.hint.set_markup(&format!(
                                    "<span foreground=\"{CYAN}\">TTY</span> <span foreground=\"{FG1}\">⇥</span>"
                                ));
                            } else {
                                row.hint
                                    .set_markup(&format!("<span foreground=\"{FG1}\">⇥</span>"));
                            }
                        } else {
                            row.container.remove_css_class("katana-row-top-hint");
                            if is_tty_row {
                                row.hint
                                    .set_markup(&format!("<span foreground=\"{CYAN}\">TTY</span>"));
                            } else {
                                row.hint.set_text("");
                            }
                        }
                    }

                    row.container.set_visible(true);
                } else {
                    row.container.set_visible(false);
                }
            }
        })
    };

    let refresh_query: Rc<dyn Fn()> = {
        let state = state.clone();
        let entry = entry.clone();
        let render_list = render_list.clone();
        let render_ghost = render_ghost.clone();
        Rc::new(move || {
            let query = entry.text().to_string();
            {
                let mut st = state.borrow_mut();
                let (matches, total) = rank_candidates(&query, &st.candidates, MAX_VISIBLE_ROWS);
                st.current_ghost = best_ghost_completion(&query, &st.candidates).map(str::to_string);
                st.matches = matches;
                st.matched_total = total;
                st.selected = None;
            }
            render_list();
            render_ghost();
        })
    };

    // Helper: close immediately ("guarda a katana") and execute command.
    // Routes `# katana: terminal` scripts automatically to Ghostty unless Ctrl forces bg.
    let execute_and_close: Rc<dyn Fn(String, bool, bool)> = {
        let window = window.clone();
        let dispatched = dispatched.clone();
        let state = state.clone();
        let close_app = close_app.clone();
        Rc::new(move |cmd: String, force_terminal: bool, force_bg: bool| {
            if dispatched.replace(true) {
                return;
            }
            let trimmed = cmd.trim().to_string();
            let meta = history::resolve_command_meta(&trimmed, &state.borrow().script_meta).cloned();
            let run_in_terminal = if force_terminal {
                true
            } else if force_bg {
                false
            } else {
                meta.as_ref().map(|m| m.terminal).unwrap_or(false)
            };

            // Hide immediately before spawning so there is zero visual linger/flicker.
            window.set_visible(false);
            if !trimmed.is_empty() {
                let res = if run_in_terminal {
                    let opts = TerminalOptions {
                        title: meta.as_ref().and_then(|m| m.title.clone()),
                        hold: if force_terminal {
                            HoldMode::Always
                        } else {
                            meta.as_ref().map(|m| m.hold).unwrap_or(HoldMode::Always)
                        },
                    };
                    exec::dispatch_terminal(&trimmed, &opts)
                } else {
                    exec::dispatch_background(&trimmed)
                };
                if let Err(err) = res {
                    eprintln!("katana: dispatch failed: {err}");
                }
            }
            close_app(true);
        })
    };

    // Wire mouse clicks on rows (click = auto bg/tty, Shift+click = Ghostty, Ctrl+click = bg).
    for (row_idx, row) in rows.iter().enumerate() {
        let gesture = GestureClick::new();
        let state = state.clone();
        let execute_and_close = execute_and_close.clone();
        gesture.connect_released(move |g, _, _, _| {
            let cmd = {
                let st = state.borrow();
                st.matches
                    .get(row_idx)
                    .map(|m| st.candidates[m.candidate_idx].command.clone())
            };
            if let Some(cmd) = cmd {
                let mods = g.current_event_state();
                let shift = mods.contains(ModifierType::SHIFT_MASK);
                let ctrl = mods.contains(ModifierType::CONTROL_MASK);
                execute_and_close(cmd, shift, ctrl);
            }
        });
        row.container.add_controller(gesture);
    }

    // Wire text changes & cursor position changes.
    entry.connect_changed({
        let state = state.clone();
        let refresh_query = refresh_query.clone();
        move |_| {
            if state.borrow().suppress_change {
                return;
            }
            refresh_query();
        }
    });

    entry.connect_notify_local(Some("cursor-position"), {
        let render_ghost = render_ghost.clone();
        move |_, _| {
            render_ghost();
        }
    });

    // Helper to set entry text programmatically and move cursor to end.
    let set_entry_text: Rc<dyn Fn(&str)> = {
        let state = state.clone();
        let entry = entry.clone();
        let refresh_query = refresh_query.clone();
        Rc::new(move |new_text: &str| {
            state.borrow_mut().suppress_change = true;
            entry.set_text(new_text);
            entry.set_position(-1);
            state.borrow_mut().suppress_change = false;
            refresh_query();
        })
    };

    // Capture-phase key controller on the window for crisp, deterministic keybindings.
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(PropagationPhase::Capture);
    key_ctrl.connect_key_pressed({
        let entry = entry.clone();
        let state = state.clone();
        let render_list = render_list.clone();
        let render_ghost = render_ghost.clone();
        let set_entry_text = set_entry_text.clone();
        let execute_and_close = execute_and_close.clone();
        let close_app = close_app.clone();
        move |_, key, _, mods| {
            let ctrl = mods.contains(ModifierType::CONTROL_MASK);
            let alt = mods.contains(ModifierType::ALT_MASK);
            let shift = mods.contains(ModifierType::SHIFT_MASK);

            match key {
                Key::Escape => {
                    close_app(true);
                    return gtk4::glib::Propagation::Stop;
                }
                Key::c if ctrl => {
                    close_app(true);
                    return gtk4::glib::Propagation::Stop;
                }
                Key::u if ctrl => {
                    set_entry_text("");
                    return gtk4::glib::Propagation::Stop;
                }
                Key::Return | Key::KP_Enter => {
                    let cmd = {
                        let st = state.borrow();
                        if let Some(sel) = st.selected {
                            st.matches
                                .get(sel)
                                .map(|m| st.candidates[m.candidate_idx].command.clone())
                                .unwrap_or_default()
                        } else {
                            entry.text().to_string()
                        }
                    };
                    execute_and_close(cmd, shift, ctrl);
                    return gtk4::glib::Propagation::Stop;
                }
                Key::Down | Key::KP_Down => {
                    {
                        let mut st = state.borrow_mut();
                        let len = st.matches.len();
                        if len > 0 {
                            st.selected = match st.selected {
                                None => Some(0),
                                Some(i) if i + 1 < len => Some(i + 1),
                                Some(_) => Some(0),
                            };
                        }
                    }
                    render_list();
                    render_ghost();
                    return gtk4::glib::Propagation::Stop;
                }
                Key::n | Key::j if ctrl => {
                    {
                        let mut st = state.borrow_mut();
                        let len = st.matches.len();
                        if len > 0 {
                            st.selected = match st.selected {
                                None => Some(0),
                                Some(i) if i + 1 < len => Some(i + 1),
                                Some(_) => Some(0),
                            };
                        }
                    }
                    render_list();
                    render_ghost();
                    return gtk4::glib::Propagation::Stop;
                }
                Key::Up | Key::KP_Up => {
                    {
                        let mut st = state.borrow_mut();
                        let len = st.matches.len();
                        if len > 0 {
                            st.selected = match st.selected {
                                None => Some(len - 1),
                                Some(0) => None,
                                Some(i) => Some(i - 1),
                            };
                        }
                    }
                    render_list();
                    render_ghost();
                    return gtk4::glib::Propagation::Stop;
                }
                Key::p | Key::k if ctrl => {
                    {
                        let mut st = state.borrow_mut();
                        let len = st.matches.len();
                        if len > 0 {
                            st.selected = match st.selected {
                                None => Some(len - 1),
                                Some(0) => None,
                                Some(i) => Some(i - 1),
                            };
                        }
                    }
                    render_list();
                    render_ghost();
                    return gtk4::glib::Propagation::Stop;
                }
                Key::Tab | Key::ISO_Left_Tab => {
                    let completion = {
                        let st = state.borrow();
                        if let Some(sel) = st.selected {
                            st.matches
                                .get(sel)
                                .map(|m| st.candidates[m.candidate_idx].command.clone())
                        } else if let Some(ghost) = &st.current_ghost {
                            Some(ghost.clone())
                        } else {
                            st.matches
                                .first()
                                .map(|m| st.candidates[m.candidate_idx].command.clone())
                        }
                    };
                    if let Some(text) = completion {
                        set_entry_text(&text);
                    }
                    return gtk4::glib::Propagation::Stop;
                }
                Key::Right | Key::KP_Right => {
                    let cur_text = entry.text().to_string();
                    let at_end = entry.position() as usize == cur_text.chars().count();
                    if at_end && !cur_text.is_empty() {
                        let ghost = state.borrow().current_ghost.clone();
                        if let Some(full) = ghost {
                            let next = if ctrl {
                                accept_next_word(&cur_text, &full)
                            } else {
                                full
                            };
                            set_entry_text(&next);
                            return gtk4::glib::Propagation::Stop;
                        }
                    }
                }
                Key::f if alt => {
                    let cur_text = entry.text().to_string();
                    let at_end = entry.position() as usize == cur_text.chars().count();
                    if at_end && !cur_text.is_empty() {
                        let ghost = state.borrow().current_ghost.clone();
                        if let Some(full) = ghost {
                            let next = accept_next_word(&cur_text, &full);
                            set_entry_text(&next);
                            return gtk4::glib::Propagation::Stop;
                        }
                    }
                }
                _ => {}
            }

            gtk4::glib::Propagation::Proceed
        }
    });
    window.add_controller(key_ctrl);

    // Populate initial recent history before showing the window.
    refresh_query();

    {
        let close_app = close_app.clone();
        window.connect_close_request(move |_| {
            close_app(false);
            gtk4::glib::Propagation::Proceed
        });
    }
    {
        let close_app = close_app.clone();
        window.connect_destroy(move |_| {
            close_app(false);
        });
    }

    gtk4::glib::idle_add_local_once({
        let entry = entry.clone();
        move || {
            entry.grab_focus();
        }
    });

    window.present();
    main_loop.run();
    Ok(())
}

fn apply_css(window: &Window) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&theme::css());
    gtk4::style_context_add_provider_for_display(
        &gtk4::prelude::RootExt::display(window),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
