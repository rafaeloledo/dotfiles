/// YoRHa / NieR:Automata palette aligned with yorhabar, Mako, and ddc-slider.
pub const BG0: &str = "#0b0b0e";
pub const BG1: &str = "#13131a";
pub const BG2: &str = "#1d1d26";
pub const BG_SEL: &str = "#1c1914";
pub const FG0: &str = "#dcdce8";
pub const FG1: &str = "#7a7a8e";
pub const FG_GHOST: &str = "#52556b";
pub const GOLD: &str = "#c8a86a";
pub const CYAN: &str = "#4fc8c8";
pub const AMBER: &str = "#c89040";

pub const WINDOW_WIDTH_PX: i32 = 700;

pub fn css() -> String {
    format!(
        r#"
window.katana-window {{
    background-color: {BG0};
    border: 1px solid {GOLD};
    border-radius: 0px;
}}

.katana-root {{
    background-color: {BG0};
}}

.katana-header {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 7px 14px;
}}

.katana-hud-tag {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
}}

.katana-counter {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
}}

.katana-inputbar {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 10px 14px;
}}

.katana-badge {{
    background-color: {BG2};
    border-left: 2px solid {GOLD};
    color: {GOLD};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    font-weight: 700;
    padding: 3px 9px;
    margin-right: 10px;
}}

.katana-badge-tty {{
    border-left: 2px solid {CYAN};
    color: {CYAN};
}}

.katana-chevron {{
    color: {CYAN};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 15px;
    font-weight: 700;
    margin-right: 8px;
}}

entry.katana-entry {{
    background-color: transparent;
    background-image: none;
    border: none;
    outline: none;
    box-shadow: none;
    color: {FG0};
    caret-color: {CYAN};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 13px;
    padding: 2px 0px;
    margin: 0px;
    min-height: 24px;
}}

entry.katana-entry:focus,
entry.katana-entry:focus-within {{
    outline: none;
    box-shadow: none;
    border: none;
}}

entry.katana-entry placeholder {{
    color: {FG_GHOST};
}}

label.katana-ghost {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 13px;
    padding: 2px 0px;
    margin: 0px;
    background-color: transparent;
}}

.katana-list {{
    background-color: {BG0};
    padding: 6px 10px;
}}

.katana-row {{
    background-color: transparent;
    border-left: 2px solid transparent;
    padding: 6px 10px;
    margin: 1px 0px;
}}

.katana-row:hover {{
    background-color: {BG1};
}}

.katana-row-top-hint {{
    border-left: 2px solid {BG2};
}}

.katana-row-selected {{
    background-color: {BG_SEL};
    border-left: 2px solid {GOLD};
}}

.katana-row-selected:hover {{
    background-color: {BG_SEL};
}}

.katana-row-tag {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    margin-right: 10px;
}}

.katana-row-cmd {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 12px;
    color: {FG0};
}}

.katana-row-selected .katana-row-cmd {{
    color: {GOLD};
}}

.katana-row-hint {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
    margin-left: 8px;
}}

.katana-empty {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG1};
    padding: 12px 10px;
}}

.katana-footer {{
    background-color: {BG1};
    border-top: 1px solid {BG2};
    padding: 6px 14px;
}}

.katana-footer-text {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
}}
"#
    )
}
