use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bar: BarConfig,
    pub monitors: HashMap<String, MonitorOverride>,
    pub clock: ClockConfig,
    pub sep: SepConfig,
    pub window: WindowConfig,
    pub workspaces: WorkspacesConfig,
    pub network: NetworkConfig,
    pub cpu: CpuConfig,
    pub memory: MemoryConfig,
    pub audio: AudioConfig,
    pub battery: BatteryConfig,
    pub tray: TrayConfig,
    #[serde(default)]
    pub custom: Vec<CustomModuleConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bar: BarConfig::default(),
            monitors: HashMap::new(),
            clock: ClockConfig::default(),
            sep: SepConfig::default(),
            window: WindowConfig::default(),
            workspaces: WorkspacesConfig::default(),
            network: NetworkConfig::default(),
            cpu: CpuConfig::default(),
            memory: MemoryConfig::default(),
            audio: AudioConfig::default(),
            battery: BatteryConfig::default(),
            tray: TrayConfig::default(),
            custom: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub position: String,
    pub layer: String,
    pub height: i32,
    pub exclusive: bool,
    pub left: Vec<String>,
    pub center: Vec<String>,
    pub right: Vec<String>,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            position: "top".into(),
            layer: "top".into(),
            height: 34,
            exclusive: true,
            left: vec!["clock".into(), "sep".into(), "window".into()],
            center: vec!["workspaces".into()],
            right: vec![
                "network".into(),
                "cpu".into(),
                "memory".into(),
                "audio".into(),
                "battery".into(),
                "tray".into(),
            ],
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MonitorOverride {
    pub height: Option<i32>,
    pub position: Option<String>,
    pub css_class: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ClockConfig {
    pub format: String,
    pub interval: u64,
    pub calendar: bool,
    pub calendar_month_color: String,
    pub calendar_weekday_color: String,
    pub calendar_today_color: String,
    pub on_click: Option<String>,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            format: "%A   %Y-%m-%d   %H · %M · %S".into(),
            interval: 1,
            calendar: true,
            calendar_month_color: "#c8a86a".into(),
            calendar_weekday_color: "#808090".into(),
            calendar_today_color: "#4fc8c8".into(),
            on_click: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SepConfig {
    pub text: String,
}

impl Default for SepConfig {
    fn default() -> Self {
        Self {
            text: "  ·  ".into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub format: String,
    pub empty: String,
    pub max_length: usize,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            format: "{class}  {title}".into(),
            empty: "desktop".into(),
            max_length: 64,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WorkspacesConfig {
    pub show_arrows: bool,
    pub prev_icon: String,
    pub next_icon: String,
    pub prev_cmd: Option<String>,
    pub next_cmd: Option<String>,
}

impl Default for WorkspacesConfig {
    fn default() -> Self {
        Self {
            show_arrows: true,
            prev_icon: "󰅁".into(),
            next_icon: "󰅂".into(),
            prev_cmd: None,
            next_cmd: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub interval: u64,
    pub wifi_format: String,
    pub ethernet_format: String,
    pub disconnected_format: String,
    pub on_click: Option<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            interval: 5,
            wifi_format: "󰤨  {essid}".into(),
            ethernet_format: String::new(),
            disconnected_format: "󰤭  offline".into(),
            on_click: Some("nm-connection-editor".into()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CpuConfig {
    pub format: String,
    pub interval: u64,
    pub warn: u8,
    pub crit: u8,
    pub on_click: Option<String>,
}

impl Default for CpuConfig {
    fn default() -> Self {
        Self {
            format: "󰍛  {usage:02}%".into(),
            interval: 2,
            warn: 75,
            crit: 90,
            on_click: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct MemoryConfig {
    pub format: String,
    pub interval: u64,
    pub warn: u8,
    pub crit: u8,
    pub on_click: Option<String>,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            format: "󰘚  {used}G".into(),
            interval: 5,
            warn: 75,
            crit: 90,
            on_click: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub format: String,
    pub muted_format: String,
    pub scroll_step: u32,
    pub on_click: Option<String>,
    pub on_right_click: Option<String>,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            format: "{icon}  {volume}%".into(),
            muted_format: "󰝟  muted".into(),
            scroll_step: 2,
            on_click: Some("pavucontrol".into()),
            on_right_click: Some("pamixer -t".into()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BatteryConfig {
    pub interval: u64,
    pub good: u8,
    pub warn: u8,
    pub crit: u8,
}

impl Default for BatteryConfig {
    fn default() -> Self {
        Self {
            interval: 10,
            good: 95,
            warn: 30,
            crit: 15,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TrayConfig {
    pub icon_size: i32,
    pub spacing: i32,
}

impl Default for TrayConfig {
    fn default() -> Self {
        Self {
            icon_size: 14,
            spacing: 8,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CustomModuleConfig {
    pub name: String,
    pub exec: String,
    pub interval: u64,
    pub signal: Option<i32>,
    pub on_click: Option<String>,
    pub on_right_click: Option<String>,
    pub on_middle_click: Option<String>,
    pub on_scroll_up: Option<String>,
    pub on_scroll_down: Option<String>,
    pub hide_if_empty: bool,
}

impl Default for CustomModuleConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            exec: String::new(),
            interval: 0,
            signal: None,
            on_click: None,
            on_right_click: None,
            on_middle_click: None,
            on_scroll_up: None,
            on_scroll_down: None,
            hide_if_empty: false,
        }
    }
}

pub fn default_config_dir() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("yorhabar");
        }
    }
    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/yorhabar")
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

pub fn expand_tilde(input: &str) -> String {
    if let Some(home) = home_dir() {
        let home_str = home.to_string_lossy();
        let mut out = input.replace("$HOME", &home_str);
        if out == "~" {
            return home_str.into_owned();
        }
        if let Some(rest) = out.strip_prefix("~/") {
            return format!("{home_str}/{rest}");
        }
        out = out.replace(" ~/", &format!(" {home_str}/"));
        return out;
    }
    input.to_string()
}

pub fn load_config(path: &Path) -> Result<Config> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let raw = fs::read_to_string(path)
        .with_context(|| format!("read config {}", path.display()))?;
    toml::from_str(&raw).with_context(|| format!("parse TOML config {}", path.display()))
}

pub fn load_css(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|_| include_str!("../style.css").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_config_toml_parses_cleanly() {
        let raw = include_str!("../config.toml");
        let cfg: Config = toml::from_str(raw).expect("config.toml should parse");
        assert_eq!(cfg.bar.height, 34);
        assert_eq!(cfg.monitors.get("TABLET").and_then(|m| m.height), Some(46));
        assert_eq!(cfg.custom.len(), 4);
        assert_eq!(cfg.custom[0].name, "xmrig");
        assert_eq!(cfg.custom[0].signal, Some(13));
        assert_eq!(cfg.custom[1].name, "ngrok");
        assert_eq!(cfg.custom[1].signal, Some(12));
        assert_eq!(cfg.custom[2].name, "aur");
        assert_eq!(cfg.custom[2].signal, Some(11));
        assert_eq!(cfg.custom[3].name, "brightness");
        assert_eq!(cfg.custom[3].signal, Some(10));
    }
}
