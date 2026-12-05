mod askpass;
mod backend;
mod theme;
mod ui;

use anyhow::Result;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};
use ui::InitialMode;

const PID_FILE: &str = "xmrig-blade-ui.pid";

fn main() -> Result<()> {
    // Default to GTK4's Cairo 2D renderer for flat UI/overlays: avoids ~90+ MB of
    // Vulkan/Mesa/LLVM driver mappings and GPU context startup latency.
    if env::var_os("GSK_RENDERER").is_none() {
        env::set_var("GSK_RENDERER", "cairo");
    }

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

    // Single-instance toggle: running again while open closes cleanly.
    if close_existing() {
        return Ok(());
    }

    write_pid();
    let result = ui::run(initial_mode, remove_pid);
    remove_pid();
    result
}

fn pid_file_path() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    base.join(PID_FILE)
}

fn close_existing() -> bool {
    let path = pid_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(pid) = raw.trim().parse::<i32>() else {
        let _ = fs::remove_file(&path);
        return false;
    };
    if pid == std::process::id() as i32 {
        return false;
    }

    let alive = Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    let _ = fs::remove_file(&path);
    if !alive {
        return false;
    }

    let _ = Command::new("kill").arg(pid.to_string()).status();
    true
}

fn write_pid() {
    let _ = fs::write(pid_file_path(), std::process::id().to_string());
}

fn remove_pid() {
    let _ = fs::remove_file(pid_file_path());
}
