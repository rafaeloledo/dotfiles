mod askpass;
mod backend;
mod theme;
mod ui;

use anyhow::Result;
use std::env;
use std::process;
use ui::InitialMode;
use yorha_ui::gtk::ensure_cairo_renderer;
use yorha_ui::process::SingleInstance;

const PID_FILE: &str = "xmrig-blade-ui.pid";

fn main() -> Result<()> {
    ensure_cairo_renderer();

    let mut args = env::args().skip(1);
    let mut initial_mode: Option<InitialMode> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--askpass" => {
                let prompt = args.collect::<Vec<_>>().join(" ");
                let prompt_opt = if prompt.trim().is_empty() {
                    None
                } else {
                    Some(prompt)
                };
                let ok = askpass::run(prompt_opt)?;
                if !ok {
                    process::exit(1);
                }
                return Ok(());
            }
            "--mode" => {
                if let Some(m) = args.next() {
                    initial_mode = match m.as_str() {
                        "mine" => Some(InitialMode::Mine),
                        "bench" => Some(InitialMode::Bench),
                        "gen" => Some(InitialMode::Gen),
                        _ => None,
                    };
                }
            }
            "--help" | "-h" => {
                println!("xmrig-blade-ui — YoRHa GTK4 live mining manager & askpass for xmrig-blade");
                println!("Usage:");
                println!("  xmrig-blade-ui [--mode mine|bench|gen]   Open live YoRHa manager window");
                println!("  xmrig-blade-ui --askpass [prompt]        Graphical SUDO_ASKPASS prompt");
                return Ok(());
            }
            _ => {}
        }
    }

    let instance = SingleInstance::new(PID_FILE, "xmrig-blade-ui")
        .with_exclude_args(&["--askpass"]);

    // Single-instance toggle: running again while open closes cleanly.
    if instance.close_existing(None) {
        return Ok(());
    }

    instance.write_pid();
    let cleanup = instance.clone();
    let result = ui::run(initial_mode, move || cleanup.remove_pid());
    instance.remove_pid();
    result
}
