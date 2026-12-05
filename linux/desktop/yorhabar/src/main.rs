mod audio;
mod bar;
mod clock;
mod config;
mod custom;
mod hypr;
mod sysinfo;
mod tray;

use anyhow::Result;
use bar::SignalCmd;
use std::env;
use std::fs;
use std::os::unix::io::RawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc;
use std::thread;

const PID_FILE: &str = "yorhabar.pid";
const MAX_RT_SIGNALS: i32 = 15;

static SIG_PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);
static RTMIN_BASE: AtomicI32 = AtomicI32::new(34);

extern "C" {
    fn __libc_current_sigrtmin() -> libc::c_int;
    fn __libc_current_sigrtmax() -> libc::c_int;
}

extern "C" fn handle_signal(sig: libc::c_int) {
    let fd = SIG_PIPE_WRITE.load(Ordering::Relaxed);
    if fd < 0 {
        return;
    }
    let rtmin = RTMIN_BASE.load(Ordering::Relaxed);
    let code: u8 = if sig == libc::SIGUSR1 {
        1
    } else if sig == libc::SIGUSR2 {
        2
    } else if sig > rtmin && sig <= rtmin + MAX_RT_SIGNALS {
        (100 + (sig - rtmin)) as u8
    } else {
        return;
    };
    unsafe {
        libc::write(fd, &code as *const u8 as *const libc::c_void, 1);
    }
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let mut config_path = config::default_config_dir().join("config.toml");
    let mut style_path = config::default_config_dir().join("style.css");

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "toggle" => {
                send_signal_to_running("-USR1");
                return Ok(());
            }
            "reload" => {
                send_signal_to_running("-USR2");
                return Ok(());
            }
            "signal" => {
                if let Some(n) = args.next() {
                    send_signal_to_running(&format!("-RTMIN+{n}"));
                }
                return Ok(());
            }
            "--config" | "-c" => {
                if let Some(p) = args.next() {
                    config_path = PathBuf::from(config::expand_tilde(&p));
                }
            }
            "--style" | "-s" => {
                if let Some(p) = args.next() {
                    style_path = PathBuf::from(config::expand_tilde(&p));
                }
            }
            "--help" | "-h" => {
                println!("yorhabar — ultra-lean Rust + GTK4 Wayland bar for Hyprland");
                println!("Usage: yorhabar [toggle | reload | signal <N>] [-c config.toml] [-s style.css]");
                return Ok(());
            }
            _ => {}
        }
    }

    // Replace any previous yorhabar instance cleanly on startup.
    stop_existing();
    write_pid();

    // Default to GTK4's Cairo 2D renderer for a flat status bar: avoids ~100 MB of
    // Vulkan/GL driver mappings while keeping animations and text razor-sharp.
    if env::var_os("GSK_RENDERER").is_none() {
        env::set_var("GSK_RENDERER", "cairo");
    }

    let (sig_tx, sig_rx) = mpsc::channel::<SignalCmd>();
    install_signal_handlers(sig_tx);

    let res = bar::run(config_path, style_path, sig_rx);
    remove_pid();
    res
}

fn install_signal_handlers(tx: mpsc::Sender<SignalCmd>) {
    unsafe {
        let mut fds: [RawFd; 2] = [-1, -1];
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return;
        }
        let read_fd = fds[0];
        let write_fd = fds[1];
        libc::fcntl(write_fd, libc::F_SETFL, libc::O_NONBLOCK);
        libc::fcntl(read_fd, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(write_fd, libc::F_SETFD, libc::FD_CLOEXEC);

        let rtmin = __libc_current_sigrtmin();
        let rtmax = __libc_current_sigrtmax();
        RTMIN_BASE.store(rtmin, Ordering::Relaxed);
        SIG_PIPE_WRITE.store(write_fd, Ordering::Relaxed);

        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_signal as *const () as usize;
        sa.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut sa.sa_mask);

        libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGUSR2, &sa, std::ptr::null_mut());
        for offset in 1..=MAX_RT_SIGNALS {
            let sig = rtmin + offset;
            if sig <= rtmax {
                libc::sigaction(sig, &sa, std::ptr::null_mut());
            }
        }

        thread::Builder::new()
            .name("sig-pipe".into())
            .spawn(move || {
                let mut buf = [0u8; 16];
                loop {
                    let n = libc::read(read_fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len());
                    if n <= 0 {
                        if n < 0 {
                            let err = *libc::__errno_location();
                            if err == libc::EINTR {
                                continue;
                            }
                        }
                        break;
                    }
                    for &code in &buf[..n as usize] {
                        let cmd = match code {
                            1 => SignalCmd::ToggleVisibility,
                            2 => SignalCmd::Reload,
                            101..=120 => SignalCmd::RefreshCustom((code - 100) as i32),
                            _ => continue,
                        };
                        let _ = tx.send(cmd);
                        bar::notify_main_loop();
                    }
                }
            })
            .ok();
    }
}

fn pid_file_path() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    base.join(PID_FILE)
}

fn write_pid() {
    let _ = fs::write(pid_file_path(), std::process::id().to_string());
}

fn remove_pid() {
    let _ = fs::remove_file(pid_file_path());
}

fn stop_existing() {
    let path = pid_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(pid) = raw.trim().parse::<i32>() else {
        return;
    };
    if pid == std::process::id() as i32 {
        return;
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    thread::sleep(std::time::Duration::from_millis(80));
}

fn send_signal_to_running(sig_flag: &str) {
    if let Ok(raw) = fs::read_to_string(pid_file_path()) {
        if let Ok(pid) = raw.trim().parse::<i32>() {
            let status = Command::new("kill")
                .args([sig_flag, &pid.to_string()])
                .status();
            if status.map(|s| s.success()).unwrap_or(false) {
                return;
            }
        }
    }
    let _ = Command::new("pkill")
        .args([sig_flag, "-x", "yorhabar"])
        .status();
}
