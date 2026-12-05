mod exec;
mod fuzzy;
mod history;
mod theme;
mod ui;

use anyhow::Result;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

const PID_FILE: &str = "katana.pid";

static GSK_DEFAULTED_TO_CAIRO: AtomicBool = AtomicBool::new(false);

pub fn gsk_defaulted_to_cairo() -> bool {
    GSK_DEFAULTED_TO_CAIRO.load(Ordering::Relaxed)
}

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

    // Toggle: pressing SUPER+R while Katana is already open closes it cleanly.
    if close_existing() {
        return Ok(());
    }

    // Default to GTK4's Cairo 2D renderer for a flat overlay: avoids ~90+ MB of
    // Vulkan/Mesa/LLVM driver mappings and GPU context startup latency.
    // Child processes launched by Katana clear this override in exec.rs.
    if env::var_os("GSK_RENDERER").is_none() {
        env::set_var("GSK_RENDERER", "cairo");
        GSK_DEFAULTED_TO_CAIRO.store(true, Ordering::Relaxed);
    }

    write_pid();
    let result = ui::run(remove_pid);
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

    let alive = is_katana_ui_process(pid)
        && Command::new("kill")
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

fn is_katana_ui_process(pid: i32) -> bool {
    let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return false;
    };
    if cmdline.is_empty() {
        return false;
    }
    let args: Vec<String> = cmdline
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    let Some(argv0) = args.first() else {
        return false;
    };
    let is_katana = argv0 == "katana" || argv0.ends_with("/katana");
    let is_helper = args.iter().any(|a| a == "--exec-bg" || a == "--exec-tty");
    is_katana && !is_helper
}

fn write_pid() {
    let _ = fs::write(pid_file_path(), std::process::id().to_string());
}

fn remove_pid() {
    let _ = fs::remove_file(pid_file_path());
}
