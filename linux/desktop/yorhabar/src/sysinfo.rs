use std::ffi::CStr;
use std::fs;
use std::net::Ipv4Addr;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

// ── CPU (/proc/stat) ────────────────────────────────────────────────────────

#[derive(Default)]
pub struct CpuReader {
    prev_total: u64,
    prev_idle: u64,
}

impl CpuReader {
    pub fn sample(&mut self) -> u8 {
        let Ok(raw) = fs::read_to_string("/proc/stat") else {
            return 0;
        };
        let Some(first) = raw.lines().next() else {
            return 0;
        };
        let nums: Vec<u64> = first
            .split_whitespace()
            .skip(1)
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        if nums.len() < 4 {
            return 0;
        }
        let idle = nums[3].saturating_add(*nums.get(4).unwrap_or(&0));
        let total: u64 = nums.iter().copied().sum();

        let usage = if self.prev_total > 0 && total > self.prev_total {
            let dt = total - self.prev_total;
            let di = idle.saturating_sub(self.prev_idle);
            (((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0).round() as u8
        } else {
            0
        };

        self.prev_total = total;
        self.prev_idle = idle;
        usage.min(100)
    }
}

pub fn format_cpu(fmt: &str, usage: u8) -> String {
    fmt.replace("{usage:02}", &format!("{usage:02}"))
        .replace("{usage}", &usage.to_string())
}

// ── Memory (/proc/meminfo) ──────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default)]
pub struct MemInfo {
    pub used_gib: f64,
    pub avail_gib: f64,
    pub total_gib: f64,
    pub used_pct: u8,
}

pub fn read_memory() -> MemInfo {
    let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
        return MemInfo::default();
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = parse_kb(rest);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = parse_kb(rest);
        }
        if total_kb > 0 && avail_kb > 0 {
            break;
        }
    }
    if total_kb == 0 {
        return MemInfo::default();
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let gib = 1024.0 * 1024.0;
    MemInfo {
        used_gib: used_kb as f64 / gib,
        avail_gib: avail_kb as f64 / gib,
        total_gib: total_kb as f64 / gib,
        used_pct: ((used_kb as f64 / total_kb as f64) * 100.0).round() as u8,
    }
}

pub fn format_memory(fmt: &str, mem: MemInfo) -> String {
    fmt.replace("{used}", &format!("{:.1}", mem.used_gib))
        .replace("{avail}", &format!("{:.1}", mem.avail_gib))
        .replace("{total}", &format!("{:.1}", mem.total_gib))
        .replace("{pct}", &mem.used_pct.to_string())
}

fn parse_kb(s: &str) -> u64 {
    s.split_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

// ── Network (/sys/class/net + /proc/net/dev + libc::getifaddrs) ─────────────

#[derive(Debug, Clone)]
pub enum NetKind {
    Wifi { essid: String, signal_pct: Option<u8> },
    Ethernet,
    Disconnected,
}

#[derive(Debug, Clone)]
pub struct NetSnapshot {
    pub kind: NetKind,
    pub iface: String,
    pub ip: String,
    pub rx_bps: f64,
    pub tx_bps: f64,
}

pub struct NetReader {
    prev_iface: String,
    prev_rx: u64,
    prev_tx: u64,
    prev_at: Option<Instant>,
}

impl Default for NetReader {
    fn default() -> Self {
        Self {
            prev_iface: String::new(),
            prev_rx: 0,
            prev_tx: 0,
            prev_at: None,
        }
    }
}

impl NetReader {
    pub fn sample(&mut self) -> NetSnapshot {
        let Some((iface, is_wifi)) = find_active_interface() else {
            self.prev_at = None;
            return NetSnapshot {
                kind: NetKind::Disconnected,
                iface: String::new(),
                ip: String::new(),
                rx_bps: 0.0,
                tx_bps: 0.0,
            };
        };

        let (rx, tx) = read_iface_bytes(&iface);
        let now = Instant::now();
        let (rx_bps, tx_bps) = if self.prev_iface == iface {
            if let Some(prev_at) = self.prev_at {
                let dt = now.duration_since(prev_at).as_secs_f64();
                if dt > 0.2 {
                    (
                        rx.saturating_sub(self.prev_rx) as f64 / dt,
                        tx.saturating_sub(self.prev_tx) as f64 / dt,
                    )
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };

        self.prev_iface = iface.clone();
        self.prev_rx = rx;
        self.prev_tx = tx;
        self.prev_at = Some(now);

        let ip = get_ipv4_for_iface(&iface).unwrap_or_default();
        let kind = if is_wifi {
            let (essid, signal_pct) = read_wifi_info(&iface);
            NetKind::Wifi { essid, signal_pct }
        } else {
            NetKind::Ethernet
        };

        NetSnapshot {
            kind,
            iface,
            ip,
            rx_bps,
            tx_bps,
        }
    }
}

fn find_active_interface() -> Option<(String, bool)> {
    let entries = fs::read_dir("/sys/class/net").ok()?;
    let mut eth_candidate: Option<String> = None;
    let mut wifi_candidate: Option<String> = None;

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "lo"
            || name.starts_with("docker")
            || name.starts_with("br-")
            || name.starts_with("veth")
            || name.starts_with("virbr")
            || name.starts_with("tailscale")
            || name.starts_with("wg")
            || name.starts_with("tun")
        {
            continue;
        }
        let path = entry.path();
        let state = fs::read_to_string(path.join("operstate")).unwrap_or_default();
        if state.trim() != "up" {
            continue;
        }
        let is_wifi = path.join("wireless").exists();
        if is_wifi {
            wifi_candidate = Some(name);
        } else if eth_candidate.is_none() {
            eth_candidate = Some(name);
        }
    }

    // Prefer ethernet if both are up.
    if let Some(eth) = eth_candidate {
        return Some((eth, false));
    }
    wifi_candidate.map(|w| (w, true))
}

fn read_iface_bytes(iface: &str) -> (u64, u64) {
    let Ok(raw) = fs::read_to_string("/proc/net/dev") else {
        return (0, 0);
    };
    let needle = format!("{iface}:");
    for line in raw.lines().skip(2) {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix(&needle) {
            let cols: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|s| s.parse::<u64>().ok())
                .collect();
            if cols.len() >= 9 {
                return (cols[0], cols[8]);
            }
        }
    }
    (0, 0)
}

fn read_wifi_info(iface: &str) -> (String, Option<u8>) {
    // Fast native signal read from /proc/net/wireless
    let mut signal_pct = None;
    if let Ok(raw) = fs::read_to_string("/proc/net/wireless") {
        let needle = format!("{iface}:");
        for line in raw.lines().skip(2) {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix(&needle) {
                if let Some(qual_str) = rest.split_whitespace().nth(1) {
                    if let Ok(q) = qual_str.trim_end_matches('.').parse::<f64>() {
                        signal_pct = Some(((q / 70.0) * 100.0).clamp(0.0, 100.0).round() as u8);
                    }
                }
            }
        }
    }

    // Query SSID via nmcli (only invoked when actually on Wi-Fi)
    let mut essid = iface.to_string();
    if let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("yes:") {
                    let parts: Vec<&str> = rest.rsplitn(2, ':').collect();
                    if parts.len() == 2 {
                        if !parts[1].is_empty() {
                            essid = parts[1].to_string();
                        }
                        if signal_pct.is_none() {
                            signal_pct = parts[0].parse::<u8>().ok();
                        }
                    }
                    break;
                }
            }
        }
    }

    (essid, signal_pct)
}

fn get_ipv4_for_iface(target: &str) -> Option<String> {
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 {
            return None;
        }
        let mut cur = ifap;
        let mut result = None;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy();
                if name == target && (*ifa.ifa_addr).sa_family as i32 == libc::AF_INET {
                    let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                    result = Some(ip.to_string());
                    break;
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
        result
    }
}

pub fn format_rate(bps: f64) -> String {
    if bps >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bps / (1024.0 * 1024.0))
    } else if bps >= 1024.0 {
        format!("{:.0} KB/s", bps / 1024.0)
    } else {
        format!("{:.0} B/s", bps)
    }
}

// ── Battery (/sys/class/power_supply/BAT*) ──────────────────────────────────

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub capacity: u8,
    pub status: String,
    pub power_watts: Option<f64>,
}

pub fn read_battery() -> Option<BatteryInfo> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let cap = fs::read_to_string(path.join("capacity"))
            .ok()?
            .trim()
            .parse::<u8>()
            .ok()?;
        let status = fs::read_to_string(path.join("status"))
            .unwrap_or_else(|_| "Unknown".into())
            .trim()
            .to_string();
        let power_watts = read_power_watts(&path);
        return Some(BatteryInfo {
            capacity: cap.min(100),
            status,
            power_watts,
        });
    }
    None
}

fn read_power_watts(path: &Path) -> Option<f64> {
    if let Ok(uw) = fs::read_to_string(path.join("power_now")) {
        if let Ok(v) = uw.trim().parse::<f64>() {
            return Some(v / 1_000_000.0);
        }
    }
    let ua = fs::read_to_string(path.join("current_now"))
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()?;
    let uv = fs::read_to_string(path.join("voltage_now"))
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()?;
    Some((ua * uv) / 1e12)
}

pub fn battery_icon(capacity: u8, status: &str) -> &'static str {
    match status {
        "Charging" => "󰂄",
        "Full" | "Not charging" => "󰚥",
        _ => {
            const ICONS: [&str; 10] = ["󰁺", "󰁻", "󰁼", "󰁽", "󰁾", "󰁿", "󰂀", "󰂁", "󰂂", "󰁹"];
            let idx = ((capacity as usize).min(99)) / 10;
            ICONS[idx]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_and_memory_formatting() {
        assert_eq!(format_cpu("󰍛  {usage:02}%", 7), "󰍛  07%");
        let mem = MemInfo {
            used_gib: 12.34,
            avail_gib: 19.66,
            total_gib: 32.0,
            used_pct: 39,
        };
        assert_eq!(format_memory("󰘚  {used}G", mem), "󰘚  12.3G");
    }

    #[test]
    fn rate_formatting() {
        assert_eq!(format_rate(512.0), "512 B/s");
        assert_eq!(format_rate(4096.0), "4 KB/s");
        assert_eq!(format_rate(2.5 * 1024.0 * 1024.0), "2.5 MB/s");
    }
}
