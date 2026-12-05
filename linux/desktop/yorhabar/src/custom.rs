use crate::config::expand_tilde;
use serde::Deserialize;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Default)]
pub struct CustomOutput {
    pub text: String,
    pub tooltip: Option<String>,
    pub classes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ClassField {
    Single(String),
    Multi(Vec<String>),
}

#[derive(Deserialize)]
struct BarJson {
    #[serde(default)]
    text: String,
    #[serde(default)]
    tooltip: Option<String>,
    #[serde(default)]
    class: Option<ClassField>,
}

/// Execute a custom module command synchronously (call from a background thread).
pub fn run_exec(cmd: &str) -> CustomOutput {
    let expanded = expand_tilde(cmd);
    let Ok(out) = Command::new("sh")
        .args(["-c", &expanded])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return CustomOutput::default();
    };

    let raw = String::from_utf8_lossy(&out.stdout);
    let first_non_empty = raw
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();

    parse_output(first_non_empty)
}

pub fn parse_output(line: &str) -> CustomOutput {
    if line.is_empty() {
        return CustomOutput::default();
    }
    if line.starts_with('{') {
        if let Ok(parsed) = serde_json::from_str::<BarJson>(line) {
            let classes = match parsed.class {
                Some(ClassField::Single(s)) => s
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
                Some(ClassField::Multi(v)) => v,
                None => Vec::new(),
            };
            return CustomOutput {
                text: parsed.text,
                tooltip: parsed.tooltip.filter(|t| !t.is_empty()),
                classes,
            };
        }
    }
    CustomOutput {
        text: line.to_string(),
        tooltip: None,
        classes: Vec::new(),
    }
}

/// Spawn an action command detached (`setsid`) so click/scroll handlers never block the bar.
pub fn spawn_detached(cmd: &str) {
    let expanded = expand_tilde(cmd);
    if expanded.trim().is_empty() {
        return;
    }
    let mut child = Command::new("sh");
    child
        .args(["-c", &expanded])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    unsafe {
        child.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let _ = child.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bar_json_and_plain_text() {
        let json = r#"{"text":"󰃠 70%","tooltip":"<b>LG</b>\n70%","class":"low"}"#;
        let out = parse_output(json);
        assert_eq!(out.text, "󰃠 70%");
        assert_eq!(out.tooltip.as_deref(), Some("<b>LG</b>\n70%"));
        assert_eq!(out.classes, vec!["low"]);

        let plain = parse_output("hello");
        assert_eq!(plain.text, "hello");
        assert!(plain.classes.is_empty());
    }
}
