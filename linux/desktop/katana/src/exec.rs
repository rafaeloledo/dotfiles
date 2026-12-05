use crate::history::{self, HoldMode};
use anyhow::{Context, Result};
use std::env;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct TerminalOptions {
    pub title: Option<String>,
    pub hold: HoldMode,
}

pub fn hold_wrapper(hold: HoldMode) -> &'static str {
    match hold {
        HoldMode::Always => {
            "eval $argv[1]; set _s $status; echo; read -n 1 -P \"◈ [exit $_s] press any key...\""
        }
        HoldMode::OnError => {
            "eval $argv[1]; set _s $status; if test $_s -ne 0; echo; read -n 1 -P \"◈ [exit $_s] press any key...\"; end"
        }
        HoldMode::Never => "eval $argv[1]",
    }
}

/// Immediately spawn a detached `katana --exec-bg <cmd>` process and return.
/// The UI closes instantly while the detached child runs Fish in the background.
pub fn dispatch_background(cmd: &str) -> Result<()> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let exe = env::current_exe().context("resolve katana binary path")?;
    let mut child = Command::new(exe);
    if crate::gsk_defaulted_to_cairo() {
        child.env_remove("GSK_RENDERER");
    }
    child
        .arg("--exec-bg")
        .arg(trimmed)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Detach into a new session so closing Katana never sends SIGHUP to the command.
    unsafe {
        child.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    child.spawn().context("spawn background katana runner")?;
    Ok(())
}

/// Run the command visibly inside Ghostty (used for Shift+Enter and `# katana: terminal` scripts).
pub fn dispatch_terminal(cmd: &str, opts: &TerminalOptions) -> Result<()> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    history::append_to_fish_history(trimmed);

    let wrapper = hold_wrapper(opts.hold);
    let mut child = Command::new("ghostty");
    if crate::gsk_defaulted_to_cairo() {
        child.env_remove("GSK_RENDERER");
    }
    if let Some(title) = opts.title.as_deref() {
        if !title.is_empty() {
            child.arg(format!("--title={title}"));
        }
    }
    child
        .env("KATANA_TTY", "1")
        .args(["-e", "fish", "-c", wrapper, "--", trimmed])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if let Some(home) = history::home_dir() {
        child.current_dir(home);
    }

    unsafe {
        child.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    child.spawn().context("spawn ghostty terminal")?;
    Ok(())
}

/// Executed inside the detached `--exec-bg` child process:
/// 1. Persists command to Fish history.
/// 2. Runs `fish -c <cmd>` completely hidden (no terminal / no flicker).
/// 3. Silent on exit 0; sends a concise Mako notification only on failure.
pub fn run_exec_bg(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }

    history::append_to_fish_history(trimmed);

    let err_path = stderr_capture_path();
    let err_file = File::create(&err_path).ok();

    let mut proc = Command::new("fish");
    proc.args(["-c", trimmed])
        .stdin(Stdio::null())
        .stdout(Stdio::null());

    if let Some(file) = err_file {
        proc.stderr(Stdio::from(file));
    } else {
        proc.stderr(Stdio::null());
    }

    if let Some(home) = history::home_dir() {
        proc.current_dir(home);
    }

    let started = Instant::now();
    match proc.status() {
        Ok(status) => {
            let elapsed = started.elapsed();
            let err_snippet = read_stderr_tail(&err_path);
            let _ = fs::remove_file(&err_path);

            if status.success() {
                return;
            }

            let code = status.code().unwrap_or(1);
            // Ignore manual termination signals on long-lived GUI/background apps.
            if matches!(code, 130 | 137 | 143) && elapsed >= Duration::from_secs(5) {
                return;
            }

            notify_error(trimmed, code, &err_snippet);
        }
        Err(err) => {
            let _ = fs::remove_file(&err_path);
            notify_error(trimmed, 127, &err.to_string());
        }
    }
}

fn stderr_capture_path() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    base.join(format!("katana-err-{}.log", std::process::id()))
}

fn read_stderr_tail(path: &PathBuf) -> String {
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len == 0 {
        return String::new();
    }
    let start = len.saturating_sub(4096);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let tail_start = lines.len().saturating_sub(3);
    let joined = lines[tail_start..].join("\n");
    truncate_chars(&joined, 240)
}

fn notify_error(cmd: &str, code: i32, stderr: &str) {
    let short_cmd = truncate_chars(cmd, 48);
    let summary = format!("EXIT {code}  ·  {short_cmd}");
    let body = if stderr.is_empty() {
        "Command exited with non-zero status.".to_string()
    } else {
        stderr.to_string()
    };

    let _ = Command::new("notify-send")
        .args(["-a", "KATANA", "-u", "critical", &summary, &body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_wrappers_match_modes() {
        assert!(hold_wrapper(HoldMode::Always).contains("press any key"));
        assert!(!hold_wrapper(HoldMode::Always).contains("test $_s -ne 0"));
        assert!(hold_wrapper(HoldMode::OnError).contains("test $_s -ne 0"));
        assert_eq!(hold_wrapper(HoldMode::Never), "eval $argv[1]");
    }
}
