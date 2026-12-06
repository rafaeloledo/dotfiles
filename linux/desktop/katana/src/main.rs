mod exec;
mod fuzzy;
mod history;
mod theme;
mod ui;

use anyhow::Result;
use std::env;
use yorha_ui::gtk::ensure_cairo_renderer;
use yorha_ui::process::SingleInstance;

const PID_FILE: &str = "katana.pid";

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    if let Some(flag) = args.next() {
        match flag.as_str() {
            "--exec-bg" => {
                let cmd = args.collect::<Vec<_>>().join(" ");
                exec::run_exec_bg(&cmd);
                return Ok(());
            }
            "--exec-tty" => {
                let cmd = args.collect::<Vec<_>>().join(" ");
                let catalog = history::load_all_candidates();
                let opts = history::resolve_command_meta(&cmd, &catalog.script_meta)
                    .map(|m| exec::TerminalOptions {
                        title: m.title.clone(),
                        hold: m.hold,
                    })
                    .unwrap_or_default();
                exec::dispatch_terminal(&cmd, &opts)?;
                return Ok(());
            }
            "--help" | "-h" => {
                println!("katana — YoRHa quick Fish command overlay for Hyprland");
                println!("Usage: katana [--exec-bg <cmd> | --exec-tty <cmd>]");
                return Ok(());
            }
            _ => {}
        }
    }

    let instance = SingleInstance::new(PID_FILE, "katana")
        .with_exclude_args(&["--exec-bg", "--exec-tty"]);

    // Toggle: pressing SUPER+R while Katana is already open closes it cleanly.
    if instance.close_existing(None) {
        return Ok(());
    }

    // Default to GTK4's Cairo 2D renderer for a flat overlay.
    // Child processes launched by Katana clear this override in exec.rs.
    ensure_cairo_renderer();

    instance.write_pid();
    let cleanup = instance.clone();
    let result = ui::run(move || cleanup.remove_pid());
    instance.remove_pid();
    result
}
