use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HoldMode {
    #[default]
    Always,
    OnError,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptMeta {
    pub terminal: bool,
    pub title: Option<String>,
    pub hold: HoldMode,
    pub desc: Option<String>,
    pub presets: Vec<String>,
}

pub struct LoadedCatalog {
    pub candidates: Vec<Candidate>,
    pub script_meta: HashMap<String, ScriptMeta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceKind {
    History,
    TerminalScript,
    Script,
    Alias,
    Binary,
}

impl SourceKind {
    pub fn tag(self) -> &'static str {
        match self {
            SourceKind::History => "HIST",
            SourceKind::TerminalScript => "TTY ",
            SourceKind::Script => "SCR ",
            SourceKind::Alias => "ALS ",
            SourceKind::Binary => "BIN ",
        }
    }

    pub fn priority_bonus(self) -> i64 {
        match self {
            SourceKind::History => 180,
            SourceKind::TerminalScript => 140,
            SourceKind::Script => 110,
            SourceKind::Alias => 90,
            SourceKind::Binary => 30,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub command: String,
    pub command_lower: String,
    pub kind: SourceKind,
    pub count: u32,
    pub last_when: u64,
    pub recency_rank: usize,
}

impl Candidate {
    pub fn new(command: String, kind: SourceKind, count: u32, last_when: u64, recency_rank: usize) -> Self {
        let command_lower = command.to_lowercase();
        Self {
            command,
            command_lower,
            kind,
            count,
            last_when,
            recency_rank,
        }
    }
}

pub fn fish_history_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("fish/fish_history"));
        }
    }
    home_dir().map(|h| h.join(".local/share/fish/fish_history"))
}

pub fn fish_config_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("fish/config.fish"));
        }
    }
    home_dir().map(|h| h.join(".config/fish/config.fish"))
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

/// Unescape a single `- cmd:` line from Fish's `fish_history` format.
/// Fish escapes `\` as `\\` and newline as `\n`.
pub fn unescape_fish_cmd(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Escape a command for writing back into Fish's `fish_history` format.
pub fn escape_fish_cmd(cmd: &str) -> String {
    let mut out = String::with_capacity(cmd.len() + 8);
    for ch in cmd.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

/// Parse Fish history text into deduplicated candidates ordered by most recent first.
pub fn parse_fish_history_str(content: &str) -> Vec<Candidate> {
    struct Entry {
        count: u32,
        last_when: u64,
        last_order: usize,
    }

    let mut entries: HashMap<String, Entry> = HashMap::new();
    let mut current_cmd: Option<String> = None;
    let mut current_when: u64 = 0;
    let mut order: usize = 0;

    let flush = |cmd_opt: &mut Option<String>,
                 when: &mut u64,
                 order: &mut usize,
                 map: &mut HashMap<String, Entry>| {
        if let Some(cmd) = cmd_opt.take() {
            let trimmed = cmd.trim();
            // Skip empty commands or multi-line script dumps that don't fit a quick runner.
            if !trimmed.is_empty() && !trimmed.contains('\n') {
                *order += 1;
                let ord = *order;
                let w = *when;
                map.entry(trimmed.to_string())
                    .and_modify(|e| {
                        e.count = e.count.saturating_add(1);
                        if w >= e.last_when {
                            e.last_when = w;
                        }
                        e.last_order = ord;
                    })
                    .or_insert(Entry {
                        count: 1,
                        last_when: w,
                        last_order: ord,
                    });
            }
        }
        *when = 0;
    };

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("- cmd: ") {
            flush(&mut current_cmd, &mut current_when, &mut order, &mut entries);
            current_cmd = Some(unescape_fish_cmd(rest));
        } else if let Some(rest) = line.strip_prefix("  when: ") {
            if let Ok(ts) = rest.trim().parse::<u64>() {
                current_when = ts;
            }
        }
    }
    flush(&mut current_cmd, &mut current_when, &mut order, &mut entries);

    let mut ordered: Vec<(String, Entry)> = entries.into_iter().collect();
    ordered.sort_by(|a, b| {
        b.1.last_when
            .cmp(&a.1.last_when)
            .then_with(|| b.1.last_order.cmp(&a.1.last_order))
    });

    ordered
        .into_iter()
        .enumerate()
        .map(|(rank, (cmd, e))| Candidate::new(cmd, SourceKind::History, e.count, e.last_when, rank))
        .collect()
}

/// Append a single executed command to Fish's history file so it shows up in both
/// Katana and regular Fish sessions immediately.
pub fn append_to_fish_history(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }
    let Some(path) = fish_history_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let escaped = escape_fish_cmd(trimmed);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "- cmd: {escaped}\n  when: {now}");
    }
}

/// Extract `alias <name> ...` definitions from `config.fish` without spawning Fish.
pub fn parse_fish_aliases_str(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("alias ") {
            let token = rest
                .trim_start()
                .split(|c: char| c.is_whitespace() || c == '=')
                .next()
                .unwrap_or("");
            if !token.is_empty() && !token.starts_with('-') {
                out.push(token.to_string());
            }
        }
    }
    out
}

/// Parse `# katana: ...` directive comments from the header of a script.
/// Supported directives:
/// - `# katana: terminal` (or `tty` / `interactive`)
/// - `# katana: title=<window title>`
/// - `# katana: hold=always|on-error|never`
/// - `# katana: desc=<short description>`
/// - `# katana: preset <args>`
pub fn parse_script_meta_str(header: &str) -> ScriptMeta {
    let mut meta = ScriptMeta::default();
    for line in header.lines().take(24) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("#!") {
            continue;
        }
        let Some(rest) = trimmed
            .strip_prefix("# katana:")
            .or_else(|| trimmed.strip_prefix("#katana:"))
        else {
            if !trimmed.starts_with('#') {
                break;
            }
            continue;
        };
        let directive = rest.trim();
        if directive.is_empty() {
            continue;
        }
        let lower = directive.to_lowercase();
        if matches!(lower.as_str(), "terminal" | "tty" | "interactive") {
            meta.terminal = true;
        } else if let Some(val) = directive.strip_prefix("title=") {
            let v = val.trim();
            if !v.is_empty() {
                meta.title = Some(v.to_string());
            }
        } else if let Some(val) = directive.strip_prefix("hold=") {
            meta.hold = match val.trim().to_lowercase().as_str() {
                "on-error" | "onerror" | "error" => HoldMode::OnError,
                "never" | "false" | "none" | "off" => HoldMode::Never,
                _ => HoldMode::Always,
            };
        } else if let Some(val) = directive.strip_prefix("desc=") {
            let v = val.trim();
            if !v.is_empty() {
                meta.desc = Some(v.to_string());
            }
        } else if let Some(val) = directive.strip_prefix("preset ") {
            let v = val.trim();
            if !v.is_empty() {
                meta.presets.push(v.to_string());
            }
        }
    }
    meta
}

/// Read up to 1 KiB of a script header if it begins with `#!` (skips compiled binaries in 2 bytes).
fn read_script_meta(path: &Path) -> ScriptMeta {
    let Ok(mut file) = File::open(path) else {
        return ScriptMeta::default();
    };
    let mut buf = [0u8; 1024];
    let Ok(n) = file.read(&mut buf) else {
        return ScriptMeta::default();
    };
    if n < 2 || &buf[..2] != b"#!" {
        return ScriptMeta::default();
    }
    let header = String::from_utf8_lossy(&buf[..n]);
    parse_script_meta_str(&header)
}

/// Resolve the leading executable name of a shell command against known script metadata.
/// Skips wrappers like `sudo`, `env`, `nice`, and `VAR=value` assignments, and strips directory paths.
pub fn resolve_command_meta<'a>(
    cmd: &str,
    script_meta: &'a HashMap<String, ScriptMeta>,
) -> Option<&'a ScriptMeta> {
    let mut tokens = cmd.split_whitespace().peekable();
    while let Some(tok) = tokens.next() {
        // Strip surrounding quotes if any
        let clean = tok.trim_matches(|c| c == '"' || c == '\'');
        if clean.is_empty() {
            continue;
        }
        // Skip inline environment variable assignments (FOO=bar)
        if clean.contains('=') && !clean.starts_with('-') && !clean.starts_with('/') {
            continue;
        }
        match clean {
            "sudo" | "doas" | "env" => {
                // Skip short/long flags of sudo/env
                while let Some(&next) = tokens.peek() {
                    if next.starts_with('-') {
                        let flag = tokens.next().unwrap();
                        if matches!(flag, "-u" | "-g" | "-C" | "-h" | "-p") {
                            let _ = tokens.next();
                        }
                    } else {
                        break;
                    }
                }
                continue;
            }
            "nice" => {
                if let Some(&next) = tokens.peek() {
                    if next == "-n" {
                        let _ = tokens.next();
                        let _ = tokens.next();
                    } else if next.starts_with('-') {
                        let _ = tokens.next();
                    }
                }
                continue;
            }
            "exec" | "command" | "time" => continue,
            _ => {
                let basename = Path::new(clean)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(clean);
                return script_meta.get(basename);
            }
        }
    }
    None
}

/// Load all candidates (Fish history, `~/.local/scripts`, Fish aliases, `$PATH` binaries)
/// purely from disk in a few milliseconds — never spawning Fish.
pub fn load_all_candidates() -> LoadedCatalog {
    let mut seen: HashSet<String> = HashSet::new();
    let mut all: Vec<Candidate> = Vec::with_capacity(2048);
    let mut script_meta: HashMap<String, ScriptMeta> = HashMap::new();

    // 1. Fish history (highest priority, ordered by recency)
    if let Some(path) = fish_history_path() {
        if let Ok(content) = fs::read_to_string(path) {
            for cand in parse_fish_history_str(&content) {
                if seen.insert(cand.command.clone()) {
                    all.push(cand);
                }
            }
        }
    }

    // 2. Personal scripts (~/.local/scripts) + `# katana:` directives/presets
    if let Some(home) = home_dir() {
        let scripts_dir = home.join(".local/scripts");
        for name in list_executables(&scripts_dir) {
            let meta = read_script_meta(&scripts_dir.join(&name));
            let kind = if meta.terminal {
                SourceKind::TerminalScript
            } else {
                SourceKind::Script
            };
            let presets = meta.presets.clone();
            if meta.terminal || meta.title.is_some() || meta.desc.is_some() || !meta.presets.is_empty() {
                script_meta.insert(name.clone(), meta);
            }
            if seen.insert(name.clone()) {
                all.push(Candidate::new(name.clone(), kind, 0, 0, usize::MAX));
            }
            for preset_args in presets {
                let full_cmd = format!("{name} {preset_args}");
                if seen.insert(full_cmd.clone()) {
                    all.push(Candidate::new(full_cmd, kind, 0, 0, usize::MAX));
                }
            }
        }
    }

    // 3. Aliases from ~/.config/fish/config.fish
    if let Some(cfg) = fish_config_path() {
        if let Ok(content) = fs::read_to_string(cfg) {
            for name in parse_fish_aliases_str(&content) {
                if seen.insert(name.clone()) {
                    all.push(Candidate::new(name, SourceKind::Alias, 0, 0, usize::MAX));
                }
            }
        }
    }

    // 4. Executables in $PATH + standard user bin dirs (in case Hyprland's PATH is minimal)
    let mut path_dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();

    if let Some(home) = home_dir() {
        for extra in [
            "bin",
            ".local/bin",
            ".cargo/bin",
            "go/bin",
            ".npm-global/bin",
            ".nix-profile/bin",
        ] {
            let p = home.join(extra);
            if !path_dirs.contains(&p) {
                path_dirs.push(p);
            }
        }
    }

    let mut visited_dirs: HashSet<PathBuf> = HashSet::new();
    let mut bins: Vec<String> = Vec::new();
    for dir in path_dirs {
        let canonical = fs::canonicalize(&dir).unwrap_or(dir);
        if !visited_dirs.insert(canonical.clone()) {
            continue;
        }
        bins.extend(list_executables(&canonical));
    }
    bins.sort();
    bins.dedup();

    for name in bins {
        if seen.insert(name.clone()) {
            all.push(Candidate::new(name, SourceKind::Binary, 0, 0, usize::MAX));
        }
    }

    LoadedCatalog {
        candidates: all,
        script_meta,
    }
}

fn list_executables(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if meta.permissions().mode() & 0o111 == 0 {
            continue;
        }
        if let Some(name) = entry.file_name().to_str() {
            if !name.starts_with('.') {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_and_escape_roundtrip() {
        let raw = r"echo hello\\world";
        assert_eq!(unescape_fish_cmd(raw), r"echo hello\world");
        assert_eq!(escape_fish_cmd(r"echo hello\world"), raw);
    }

    #[test]
    fn parse_history_deduplicates_and_orders_most_recent_first() {
        let sample = "\
- cmd: git status
  when: 100
- cmd: cargo build
  when: 200
- cmd: git status
  when: 300
- cmd: echo a\\nb
  when: 400
";
        let cands = parse_fish_history_str(sample);
        assert_eq!(cands.len(), 2);
        assert_eq!(cands[0].command, "git status");
        assert_eq!(cands[0].count, 2);
        assert_eq!(cands[0].last_when, 300);
        assert_eq!(cands[1].command, "cargo build");
        assert_eq!(cands[1].count, 1);
    }

    #[test]
    fn parse_aliases_from_config_fish() {
        let sample = "\
# comment
alias gst \"git status\"
alias v \"nvim\"
alias l \"eza -lga --icons\"
";
        assert_eq!(parse_fish_aliases_str(sample), vec!["gst", "v", "l"]);
    }

    #[test]
    fn parse_script_directives_and_resolve_command() {
        let header = "\
#!/usr/bin/env bash
# katana: terminal
# katana: title=YORHA // XMRIG-BLADE
# katana: hold=on-error
# katana: desc=Adaptive XMRig launcher
# katana: preset --bench
# katana: preset --gen
echo hello
# katana: preset --ignored-after-code
";
        let meta = parse_script_meta_str(header);
        assert!(meta.terminal);
        assert_eq!(meta.title.as_deref(), Some("YORHA // XMRIG-BLADE"));
        assert_eq!(meta.hold, HoldMode::OnError);
        assert_eq!(meta.desc.as_deref(), Some("Adaptive XMRig launcher"));
        assert_eq!(meta.presets, vec!["--bench", "--gen"]);

        let mut map = HashMap::new();
        map.insert("xmrig-blade".to_string(), meta);

        assert!(resolve_command_meta("xmrig-blade", &map).is_some());
        assert!(resolve_command_meta("xmrig-blade 7 --bench", &map).is_some());
        assert!(resolve_command_meta("sudo nice -n -10 ~/.local/scripts/xmrig-blade 7", &map).is_some());
        assert!(resolve_command_meta("FOO=1 xmrig-blade --gen 6", &map).is_some());
        assert!(resolve_command_meta("git status", &map).is_none());
    }
}

