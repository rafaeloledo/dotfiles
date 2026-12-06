use crate::bar;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashSet;
use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct WorkspaceInfo {
    pub id: i32,
    pub name: String,
    pub active: bool,
    pub urgent: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ActiveWindowInfo {
    pub class: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct HyprSnapshot {
    pub workspaces: Vec<WorkspaceInfo>,
    pub active_window: ActiveWindowInfo,
}

#[derive(Debug, Clone)]
pub enum HyprEvent {
    Snapshot(HyprSnapshot),
    ActiveWindow(ActiveWindowInfo),
    MonitorsChanged,
}

#[derive(Deserialize)]
struct RawWorkspace {
    id: i32,
    name: String,
}

#[derive(Deserialize)]
struct RawActiveWorkspace {
    id: i32,
}

#[derive(Deserialize)]
struct RawActiveWindow {
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
}

fn hypr_socket_path(filename: &str) -> Result<PathBuf> {
    let sig = env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .context("HYPRLAND_INSTANCE_SIGNATURE not set")?;
    let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let primary = PathBuf::from(&runtime).join("hypr").join(&sig).join(filename);
    if primary.exists() {
        return Ok(primary);
    }
    Ok(PathBuf::from("/tmp/hypr").join(&sig).join(filename))
}

/// Send a single request directly over Hyprland's `.socket.sock` (zero subprocess spawns).
pub fn request(cmd: &str) -> Result<String> {
    let path = hypr_socket_path(".socket.sock")?;
    let mut stream = UnixStream::connect(&path)
        .with_context(|| format!("connect {}", path.display()))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(cmd.as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

/// Dispatch a Hyprland IPC command on a background thread so UI handlers never block.
pub fn dispatch_async(cmd: impl Into<String>) {
    let cmd = cmd.into();
    thread::spawn(move || {
        let _ = request(&cmd);
    });
}

/// Dispatch a Hyprland workspace switch asynchronously over IPC.
pub fn dispatch_workspace(id: i32) {
    dispatch_async(format!("dispatch workspace {id}"));
}

pub fn query_snapshot(urgent_ids: &HashSet<i32>) -> Result<HyprSnapshot> {
    let ws_json = request("j/workspaces")?;
    let active_ws_json = request("j/activeworkspace")?;
    let active_win_json = request("j/activewindow").unwrap_or_else(|_| "{}".into());

    let raw_ws: Vec<RawWorkspace> = serde_json::from_str(&ws_json).unwrap_or_default();
    let active_id = serde_json::from_str::<RawActiveWorkspace>(&active_ws_json)
        .map(|a| a.id)
        .unwrap_or(-1);
    let win = serde_json::from_str::<RawActiveWindow>(&active_win_json).unwrap_or(RawActiveWindow {
        class: String::new(),
        title: String::new(),
    });

    let mut workspaces: Vec<WorkspaceInfo> = raw_ws
        .into_iter()
        .filter(|w| w.id > 0) // exclude special workspaces (negative IDs)
        .map(|w| WorkspaceInfo {
            active: w.id == active_id,
            urgent: urgent_ids.contains(&w.id) && w.id != active_id,
            id: w.id,
            name: w.name,
        })
        .collect();

    workspaces.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.name.cmp(&b.name)));

    Ok(HyprSnapshot {
        workspaces,
        active_window: ActiveWindowInfo {
            class: win.class,
            title: win.title,
        },
    })
}

/// Spawn an event-driven Hyprland `.socket2.sock` listener thread (0% idle CPU).
pub fn spawn_listener(tx: Sender<HyprEvent>) {
    thread::Builder::new()
        .name("hypr-ipc".into())
        .spawn(move || {
            let mut urgent_ids: HashSet<i32> = HashSet::new();

            if let Ok(snap) = query_snapshot(&urgent_ids) {
                let _ = tx.send(HyprEvent::Snapshot(snap));
                bar::notify_main_loop();
            }

            loop {
                let Ok(path) = hypr_socket_path(".socket2.sock") else {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                };
                let Ok(stream) = UnixStream::connect(&path) else {
                    thread::sleep(Duration::from_secs(1));
                    continue;
                };

                let reader = BufReader::new(stream);
                for line in reader.lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    let Some((event, data)) = line.split_once(">>") else {
                        continue;
                    };

                    match event {
                        "workspace" | "workspacev2" | "focusedmon" | "focusedmonv2" => {
                            if let Some(id) = parse_ws_id(data) {
                                urgent_ids.remove(&id);
                            }
                            if let Ok(snap) = query_snapshot(&urgent_ids) {
                                let _ = tx.send(HyprEvent::Snapshot(snap));
                                bar::notify_main_loop();
                            }
                        }
                        "createworkspace"
                        | "createworkspacev2"
                        | "destroyworkspace"
                        | "destroyworkspacev2"
                        | "moveworkspace"
                        | "moveworkspacev2"
                        | "renameworkspace" => {
                            if let Ok(snap) = query_snapshot(&urgent_ids) {
                                let _ = tx.send(HyprEvent::Snapshot(snap));
                                bar::notify_main_loop();
                            }
                        }
                        "activewindow" => {
                            let (class, title) = data.split_once(',').unwrap_or(("", ""));
                            let _ = tx.send(HyprEvent::ActiveWindow(ActiveWindowInfo {
                                class: class.to_string(),
                                title: title.to_string(),
                            }));
                            bar::notify_main_loop();
                        }
                        "urgent" => {
                            if let Some(ws_id) = workspace_id_for_address(data.trim()) {
                                urgent_ids.insert(ws_id);
                            }
                            if let Ok(snap) = query_snapshot(&urgent_ids) {
                                let _ = tx.send(HyprEvent::Snapshot(snap));
                                bar::notify_main_loop();
                            }
                        }
                        "monitoradded" | "monitoraddedv2" | "monitorremoved" | "monitorremovedv2" => {
                            let _ = tx.send(HyprEvent::MonitorsChanged);
                            if let Ok(snap) = query_snapshot(&urgent_ids) {
                                let _ = tx.send(HyprEvent::Snapshot(snap));
                            }
                            bar::notify_main_loop();
                        }
                        _ => {}
                    }
                }

                thread::sleep(Duration::from_millis(500));
            }
        })
        .ok();
}

fn parse_ws_id(data: &str) -> Option<i32> {
    data.split(',').next()?.trim().parse::<i32>().ok()
}

pub fn format_window(class: &str, title: &str, fmt: &str, empty: &str, max_len: usize) -> String {
    let class_t = class.trim();
    let title_t = title.trim();
    if class_t.is_empty() && title_t.is_empty() {
        return empty.to_string();
    }
    let rendered = fmt
        .replace("{class}", class_t)
        .replace("{title}", title_t);
    let trimmed = rendered.trim();
    if trimmed.is_empty() {
        return empty.to_string();
    }
    truncate_chars(trimmed, max_len)
}

fn workspace_id_for_address(addr: &str) -> Option<i32> {
    if addr.is_empty() {
        return None;
    }
    let normalized = addr.trim_start_matches("0x");
    let raw = request("j/clients").ok()?;
    let clients: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    for client in clients {
        let client_addr = client
            .get("address")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim_start_matches("0x");
        if client_addr.eq_ignore_ascii_case(normalized) {
            return client
                .get("workspace")
                .and_then(|w| w.get("id"))
                .and_then(|id| id.as_i64())
                .map(|id| id as i32);
        }
    }
    None
}

fn truncate_chars(s: &str, max_len: usize) -> String {
    if max_len == 0 {
        return s.to_string();
    }
    yorha_ui::text::truncate_chars(s, max_len)
}
