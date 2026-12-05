use crate::backend::escape_pango;
use crate::theme::{self, ASKPASS_WIDTH_PX, CYAN, FG1, GOLD};
use anyhow::{Context, Result};
use gtk4::gdk::Key;
use gtk4::glib::MainLoop;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, EventControllerKey, Label, Orientation, PasswordEntry, PropagationPhase,
    Window,
};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

/// Run the compact YoRHa graphical sudo askpass overlay (`SUDO_ASKPASS`).
/// Prints the password to stdout and returns Ok(true) on submit, or Ok(false) on cancel.
pub fn run(prompt: Option<String>) -> Result<bool> {
    gtk4::init().context("initialize GTK4 for askpass")?;
    if !gtk4_layer_shell::is_supported() {
        anyhow::bail!("gtk4-layer-shell is not supported on this Wayland compositor");
    }

    let window = Window::builder()
        .title("YORHA // AUTH")
        .default_width(ASKPASS_WIDTH_PX)
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("blade-window");

    window.init_layer_shell();
    window.set_namespace(Some("xmrig-blade-askpass"));
    window.set_layer(Layer::Overlay);
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(0);

    apply_css(&window);

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("blade-root");

    // Header
    let header = GtkBox::new(Orientation::Horizontal, 8);
    header.add_css_class("blade-header");

    let tag = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\" weight=\"bold\">◈</span>  \
             <span foreground=\"#dcdce8\" weight=\"bold\">YORHA</span> \
             <span foreground=\"{FG1}\">// PRIVILEGE ELEVATION</span>"
        ))
        .build();
    tag.add_css_class("blade-hud-tag");

    let scope = Label::builder()
        .use_markup(true)
        .halign(Align::End)
        .label(format!(
            "<span foreground=\"{CYAN}\" weight=\"bold\">SUDO</span>"
        ))
        .build();
    scope.add_css_class("blade-hw-badge");

    header.append(&tag);
    header.append(&scope);
    root.append(&header);

    // Body
    let body = GtkBox::new(Orientation::Vertical, 10);
    body.add_css_class("blade-askpass-body");

    let prompt_text = prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Authorization required for XMRIG-BLADE (MSR · Hugepages · Systemd)");

    let prompt_lbl = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .xalign(0.0)
        .wrap(true)
        .label(format!(
            "<span foreground=\"#dcdce8\">{}</span>",
            escape_pango(prompt_text)
        ))
        .build();
    prompt_lbl.add_css_class("blade-askpass-prompt");

    let inputbar = GtkBox::new(Orientation::Horizontal, 8);
    inputbar.add_css_class("blade-askpass-inputbar");

    let chevron = Label::builder()
        .use_markup(true)
        .label(format!(
            "<span foreground=\"{CYAN}\" weight=\"bold\">›</span>"
        ))
        .build();
    chevron.add_css_class("blade-mono");

    let pw = PasswordEntry::builder()
        .hexpand(true)
        .show_peek_icon(true)
        .placeholder_text("Enter sudo password...")
        .build();
    pw.add_css_class("blade-pw-entry");

    inputbar.append(&chevron);
    inputbar.append(&pw);

    body.append(&prompt_lbl);
    body.append(&inputbar);
    root.append(&body);

    // Footer
    let footer = GtkBox::new(Orientation::Horizontal, 8);
    footer.add_css_class("blade-footer");

    let hints = Label::builder()
        .use_markup(true)
        .halign(Align::Start)
        .hexpand(true)
        .label(format!(
            "<span foreground=\"{GOLD}\">Enter</span> <span foreground=\"{FG1}\">authorize</span>  \
             <span foreground=\"{FG1}\">·</span>  \
             <span foreground=\"{GOLD}\">Esc</span> <span foreground=\"{FG1}\">cancel</span>"
        ))
        .build();
    hints.add_css_class("blade-footer-text");
    footer.append(&hints);
    root.append(&footer);

    window.set_child(Some(&root));

    let main_loop = MainLoop::new(None, false);
    let result: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    {
        let pw_c = pw.clone();
        let res_c = result.clone();
        let win_c = window.clone();
        let ml_c = main_loop.clone();
        pw.connect_activate(move |_| {
            let text = pw_c.text().to_string();
            *res_c.borrow_mut() = Some(text);
            win_c.close();
            if ml_c.is_running() {
                ml_c.quit();
            }
        });
    }

    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(PropagationPhase::Capture);
    {
        let win_c = window.clone();
        let ml_c = main_loop.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == Key::Escape {
                win_c.close();
                if ml_c.is_running() {
                    ml_c.quit();
                }
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    window.add_controller(key_ctrl);

    {
        let ml_c = main_loop.clone();
        window.connect_close_request(move |_| {
            if ml_c.is_running() {
                ml_c.quit();
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    window.present();
    pw.grab_focus();
    main_loop.run();

    let secret = result.borrow_mut().take();
    match secret {
        Some(pass) => {
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{pass}").context("write password to stdout")?;
            stdout.flush().ok();
            Ok(true)
        }
        None => Ok(false),
    }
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
