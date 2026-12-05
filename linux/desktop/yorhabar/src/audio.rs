use crate::bar;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct AudioState {
    pub volume: u32,
    pub muted: bool,
    pub description: String,
    pub is_headphone: bool,
    pub is_headset: bool,
}

impl AudioState {
    pub fn icon(&self) -> &'static str {
        if self.muted {
            return "󰝟";
        }
        if self.is_headset {
            return "󰋎";
        }
        if self.is_headphone {
            return "󰋋";
        }
        match self.volume {
            0..=33 => "󰕿",
            34..=66 => "󰖀",
            _ => "󰕾",
        }
    }

    pub fn format_label(&self, fmt: &str, muted_fmt: &str) -> String {
        if self.muted {
            return muted_fmt.to_string();
        }
        fmt.replace("{icon}", self.icon())
            .replace("{volume}", &self.volume.to_string())
    }
}

pub fn query_audio() -> Option<AudioState> {
    // Volume & mute via wpctl (fast PipeWire native) with pactl fallback
    let (volume, muted) = query_wpctl().or_else(query_pactl_vol)?;
    let (description, is_headphone, is_headset) = query_sink_meta();

    Some(AudioState {
        volume,
        muted,
        description,
        is_headphone,
        is_headset,
    })
}

fn query_wpctl() -> Option<(u32, bool)> {
    let out = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    // Example: "Volume: 0.65" or "Volume: 0.65 [MUTED]"
    let muted = text.contains("[MUTED]");
    let val = text
        .split_whitespace()
        .nth(1)?
        .parse::<f64>()
        .ok()?;
    let pct = (val * 100.0).round().clamp(0.0, 200.0) as u32;
    Some((pct, muted))
}

fn query_pactl_vol() -> Option<(u32, bool)> {
    let vol_out = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        .ok()?;
    let mute_out = Command::new("pactl")
        .args(["get-sink-mute", "@DEFAULT_SINK@"])
        .output()
        .ok()?;

    let vol_text = String::from_utf8_lossy(&vol_out.stdout);
    let volume = vol_text
        .split('%')
        .next()?
        .split_whitespace()
        .last()?
        .parse::<u32>()
        .ok()?;
    let muted = String::from_utf8_lossy(&mute_out.stdout).contains("yes");
    Some((volume, muted))
}

fn query_sink_meta() -> (String, bool, bool) {
    let Ok(def) = Command::new("pactl").args(["get-default-sink"]).output() else {
        return ("Audio".into(), false, false);
    };
    let sink_name = String::from_utf8_lossy(&def.stdout).trim().to_string();
    if sink_name.is_empty() {
        return ("Audio".into(), false, false);
    }

    let Ok(out) = Command::new("pactl").args(["list", "sinks"]).output() else {
        return (sink_name, false, false);
    };
    let text = String::from_utf8_lossy(&out.stdout);

    let mut in_target = false;
    let mut desc = sink_name.clone();
    let mut active_port = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix("Name: ") {
            if in_target {
                break;
            }
            in_target = name.trim() == sink_name;
        } else if in_target {
            if let Some(d) = trimmed.strip_prefix("Description: ") {
                desc = d.trim().to_string();
            } else if let Some(p) = trimmed.strip_prefix("Active Port: ") {
                active_port = p.trim().to_lowercase();
            }
        }
    }

    let desc_l = desc.to_lowercase();
    let is_headset = active_port.contains("headset") || desc_l.contains("headset");
    let is_headphone = !is_headset
        && (active_port.contains("headphone") || desc_l.contains("headphone"));
    (desc, is_headphone, is_headset)
}

pub fn adjust_volume(delta_pct: i32) {
    let arg = if delta_pct >= 0 {
        format!("{delta_pct}%+")
    } else {
        format!("{}%-", delta_pct.unsigned_abs())
    };
    let _ = Command::new("wpctl")
        .args(["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &arg])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Event-driven PipeWire/PulseAudio monitor via `pactl subscribe` (0% idle CPU).
pub fn spawn_listener(tx: Sender<AudioState>) {
    thread::Builder::new()
        .name("audio-sub".into())
        .spawn(move || {
            if let Some(st) = query_audio() {
                let _ = tx.send(st);
                bar::notify_main_loop();
            }

            loop {
                let Ok(mut child) = Command::new("pactl")
                    .arg("subscribe")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                else {
                    thread::sleep(Duration::from_secs(3));
                    continue;
                };

                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if line.contains("on sink") || line.contains("on server") {
                            if let Some(st) = query_audio() {
                                let _ = tx.send(st);
                                bar::notify_main_loop();
                            }
                        }
                    }
                }
                let _ = child.wait();
                thread::sleep(Duration::from_secs(1));
            }
        })
        .ok();
}
