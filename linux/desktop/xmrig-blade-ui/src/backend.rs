use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ThreadProfile {
    pub threads: usize,
    pub tier: String,
    pub affinity: String,
    pub cpus: Vec<usize>,
    pub priority: i32,
    pub nice: i32,
    pub use_1gb: bool,
    pub no_yield: bool,
    pub source: String,
    pub strategy_note: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BladeInfo {
    pub cpu_model: String,
    #[allow(dead_code)]
    pub cpu_asm: String,
    pub phys_cores: usize,
    pub logical_cpus: usize,
    pub l3_mib: usize,
    pub l3_max_threads: usize,
    pub default_threads: usize,
    pub governor: String,
    pub temp_c: String,
    pub core_primaries: Vec<usize>,
    pub core_siblings: Vec<i32>,
    pub interfering_units: Vec<String>,
    #[allow(dead_code)]
    pub skipped_units: Vec<String>,
    pub profiles: Vec<ThreadProfile>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThreadRate {
    #[serde(default)]
    pub affinity: i32,
    #[serde(default)]
    pub hr_10s: f64,
    #[serde(default)]
    pub hr_60s: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DaemonStatus {
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub pid: u32,
    #[serde(default)]
    pub threads: usize,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub affinity: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub cpus: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub api_port: u16,
    #[serde(default)]
    #[allow(dead_code)]
    pub started_at: u64,
    #[serde(default)]
    pub uptime_sec: u64,
    #[serde(default)]
    pub hashrate_10s: f64,
    #[serde(default)]
    pub hashrate_60s: f64,
    #[serde(default)]
    pub hashrate_15m: f64,
    #[serde(default)]
    pub hashrate_highest: f64,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub algo: String,
    #[serde(default)]
    pub pool: String,
    #[serde(default)]
    pub ping_ms: u64,
    #[serde(default)]
    pub diff: u64,
    #[serde(default)]
    pub shares_accepted: u64,
    #[serde(default)]
    pub shares_rejected: u64,
    #[serde(default)]
    pub msr: bool,
    #[serde(default)]
    pub hugepages_alloc: u64,
    #[serde(default)]
    pub hugepages_total: u64,
    #[serde(default)]
    pub thread_rates: Vec<ThreadRate>,
    #[serde(default)]
    pub temp_c: String,
    #[serde(default)]
    pub pending_restore: bool,
    #[serde(default)]
    pub log_tail: String,
    #[serde(default)]
    pub xmrig_log_lines: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    pub no_isolate: bool,
    pub keep_bt: bool,
    pub theoretical: bool,
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

/// Resolve the `xmrig-blade` executable path.
pub fn resolve_script_path() -> PathBuf {
    if let Ok(explicit) = env::var("XMRIG_BLADE_SCRIPT") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return p;
        }
    }

    if let Some(home) = home_dir() {
        let candidates = [
            home.join(".local/scripts/xmrig-blade"),
            home.join("dotfiles/linux/system/scripts/xmrig-blade"),
        ];
        for c in candidates {
            if c.exists() {
                return c;
            }
        }
    }

    PathBuf::from("xmrig-blade")
}

pub fn info_cache_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CACHE_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("xmrig-blade").join("info-cache.json"));
        }
    }
    home_dir().map(|h| h.join(".cache").join("xmrig-blade").join("info-cache.json"))
}

pub fn load_cached_info() -> Option<BladeInfo> {
    let path = info_cache_path()?;
    let bytes = fs::read(path).ok()?;
    let info: BladeInfo = serde_json::from_slice(&bytes).ok()?;
    if info.logical_cpus == 0 || info.profiles.is_empty() {
        return None;
    }
    Some(info)
}

fn save_cached_info(info: &BladeInfo) {
    let Some(path) = info_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(bytes) = serde_json::to_vec(info) else {
        return;
    };
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    if fs::write(&tmp, bytes).is_ok() {
        if fs::rename(&tmp, &path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

pub fn load_info() -> Result<BladeInfo> {
    let script = resolve_script_path();
    let out = Command::new(&script)
        .arg("--info-json")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .with_context(|| format!("execute {} --info-json", script.display()))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("xmrig-blade --info-json failed: {}", err.trim());
    }

    let info: BladeInfo =
        serde_json::from_slice(&out.stdout).context("parse xmrig-blade --info-json output")?;
    save_cached_info(&info);
    Ok(info)
}

pub fn load_status() -> Result<DaemonStatus> {
    let script = resolve_script_path();
    let out = Command::new(&script)
        .arg("--status-json")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .with_context(|| format!("execute {} --status-json", script.display()))?;

    if !out.status.success() {
        anyhow::bail!("xmrig-blade --status-json exited with {}", out.status);
    }

    serde_json::from_slice(&out.stdout).context("parse xmrig-blade --status-json output")
}

/// Toggle pause/resume on the active miner via local JSON-RPC (no sudo).
pub fn toggle_pause() -> Result<String> {
    let script = resolve_script_path();
    let out = Command::new(&script)
        .arg("--toggle-pause")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("run xmrig-blade --toggle-pause")?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.trim();
        if msg.is_empty() {
            anyhow::bail!("HTTP API not ready yet");
        }
        anyhow::bail!("{msg}");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Run `xmrig-blade --gen <N>` synchronously (instant, copies to Wayland clipboard, no sudo).
pub fn run_gen_copy(threads: usize, opts: &LaunchOptions) -> Result<()> {
    let script = resolve_script_path();
    let mut cmd = Command::new(&script);
    cmd.args(["--gen", &threads.to_string()]);
    if opts.theoretical {
        cmd.arg("--theoretical");
    }
    let status = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("run xmrig-blade --gen")?;

    if !status.success() {
        anyhow::bail!("xmrig-blade --gen exited with status {status}");
    }
    Ok(())
}

/// Spawn a detached `xmrig-blade` command in a new session with graphical askpass enabled.
pub fn spawn_detached(args: &[String], opts: &LaunchOptions) -> Result<()> {
    let script = resolve_script_path();
    let mut cmd = Command::new(&script);
    cmd.args(args);
    if opts.no_isolate {
        cmd.arg("--no-isolate");
    }
    if opts.keep_bt {
        cmd.arg("--keep-bt");
    }
    if opts.theoretical {
        cmd.arg("--theoretical");
    }

    cmd.env("XMRIG_BLADE_ASKPASS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if let Some(home) = home_dir() {
        cmd.current_dir(home);
    }

    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    cmd.spawn()
        .with_context(|| format!("spawn detached {} {:?}", script.display(), args))?;
    Ok(())
}

pub fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_hashrate(hs: f64) -> String {
    if hs <= 0.0 {
        return "0.0 H/s".to_string();
    }
    if hs >= 10_000.0 {
        format!("{:.2} kH/s", hs / 1000.0)
    } else {
        format!("{hs:.1} H/s")
    }
}

pub fn format_diff(diff: u64) -> String {
    if diff >= 1_000_000_000 {
        format!("{:.2}G", diff as f64 / 1_000_000_000.0)
    } else if diff >= 1_000_000 {
        format!("{:.2}M", diff as f64 / 1_000_000.0)
    } else if diff >= 1_000 {
        format!("{:.1}K", diff as f64 / 1_000.0)
    } else {
        diff.to_string()
    }
}

/// Render a fixed-width Unicode block sparkline from recent hashrate samples.
pub fn render_sparkline(samples: &[f64], width: usize) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if width == 0 {
        return String::new();
    }
    let slice = if samples.len() > width {
        &samples[samples.len() - width..]
    } else {
        samples
    };
    let pad = width.saturating_sub(slice.len());
    let mut out = String::with_capacity(width * 3);
    for _ in 0..pad {
        out.push('·');
    }
    if slice.is_empty() {
        return out;
    }

    let min = slice.iter().copied().fold(f64::INFINITY, f64::min);
    let max = slice.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(max * 0.08).max(1.0);
    let floor = (max - span).max(0.0);

    for &v in slice {
        if v <= 0.0 {
            out.push('·');
        } else {
            let norm = ((v - floor) / span).clamp(0.0, 1.0);
            let idx = ((norm * 7.0).round() as usize).min(7);
            out.push(BARS[idx]);
        }
    }
    out
}

pub fn escape_pango(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_uptime_cleanly() {
        assert_eq!(format_uptime(0), "00:00");
        assert_eq!(format_uptime(65), "01:05");
        assert_eq!(format_uptime(3661), "01:01:01");
    }

    #[test]
    fn formats_hashrate_and_diff() {
        assert_eq!(format_hashrate(0.0), "0.0 H/s");
        assert_eq!(format_hashrate(4812.4), "4812.4 H/s");
        assert_eq!(format_hashrate(12345.0), "12.35 kH/s");
        assert_eq!(format_diff(500), "500");
        assert_eq!(format_diff(50_000), "50.0K");
        assert_eq!(format_diff(286_331_153), "286.33M");
    }

    #[test]
    fn renders_fixed_width_sparkline() {
        let empty = render_sparkline(&[], 6);
        assert_eq!(empty.chars().count(), 6);
        assert_eq!(empty, "······");

        let s = render_sparkline(&[1000.0, 2000.0, 3000.0, 4000.0], 6);
        assert_eq!(s.chars().count(), 6);
        assert!(s.starts_with("··"));
        assert!(s.ends_with('█'));
    }

    #[test]
    fn escapes_pango_entities() {
        assert_eq!(escape_pango("a < b & c > d"), "a &lt; b &amp; c &gt; d");
    }
}
