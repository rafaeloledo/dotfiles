//! Single-instance PID-file lifecycle (verified via `/proc/<pid>/cmdline` and `libc::kill`)
//! and detached `setsid` command spawning.

use crate::paths;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SingleInstance {
    pid_path: PathBuf,
    exe_name: &'static str,
    exclude_args: &'static [&'static str],
}

impl SingleInstance {
    pub fn new(pid_file: &str, exe_name: &'static str) -> Self {
        Self {
            pid_path: paths::runtime_file(pid_file),
            exe_name,
            exclude_args: &[],
        }
    }

    pub fn with_exclude_args(mut self, exclude_args: &'static [&'static str]) -> Self {
        self.exclude_args = exclude_args;
        self
    }

    pub fn write_pid(&self) {
        let _ = fs::write(&self.pid_path, std::process::id().to_string());
    }

    pub fn remove_pid(&self) {
        let _ = fs::remove_file(&self.pid_path);
    }

    /// Terminate an existing verified instance if one is running.
    /// Returns `true` if a live matching instance was signaled.
    pub fn close_existing(&self, wait: Option<Duration>) -> bool {
        let Some(pid) = self.read_other_pid() else {
            return false;
        };

        let alive = self.matches_process(pid) && process_alive(pid);
        let _ = fs::remove_file(&self.pid_path);
        if !alive {
            return false;
        }

        send_sig(pid, libc::SIGTERM);
        if let Some(d) = wait {
            thread::sleep(d);
        }
        true
    }

    /// Send an arbitrary POSIX signal to a verified running instance.
    pub fn send_signal(&self, sig: i32) -> bool {
        let Some(pid) = self.read_other_pid() else {
            return false;
        };
        if !self.matches_process(pid) {
            return false;
        }
        send_sig(pid, sig)
    }

    fn read_other_pid(&self) -> Option<i32> {
        let raw = fs::read_to_string(&self.pid_path).ok()?;
        let Ok(pid) = raw.trim().parse::<i32>() else {
            let _ = fs::remove_file(&self.pid_path);
            return None;
        };
        if pid <= 1 || pid == std::process::id() as i32 {
            return None;
        }
        Some(pid)
    }

    fn matches_process(&self, pid: i32) -> bool {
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
        let name_match = argv0 == self.exe_name || argv0.ends_with(&format!("/{}", self.exe_name));
        let excluded = self
            .exclude_args
            .iter()
            .any(|flag| args.iter().any(|a| a == flag));
        name_match && !excluded
    }
}

fn process_alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

fn send_sig(pid: i32, sig: i32) -> bool {
    unsafe { libc::kill(pid, sig) == 0 }
}

/// Spawn a command detached in a new session (`setsid`) with stdio redirected to `/dev/null`.
pub fn spawn_detached(cmd: &mut Command) -> io::Result<Child> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn()
}
