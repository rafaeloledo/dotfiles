/// YoRHa / NieR:Automata palette aligned with katana, yorhabar, Mako, and ddc-slider.
pub const BG0: &str = "#0b0b0e";
pub const BG1: &str = "#13131a";
pub const BG2: &str = "#1d1d26";
pub const BG_LOG: &str = "#08080b";
pub const BG_SEL: &str = "#1c1914";
pub const FG0: &str = "#dcdce8";
pub const FG1: &str = "#7a7a8e";
pub const FG_DIM: &str = "#52556b";
pub const GOLD: &str = "#c8a86a";
pub const CYAN: &str = "#4fc8c8";
pub const AMBER: &str = "#c89040";
pub const GREEN: &str = "#7ec699";
pub const RED: &str = "#d65d5d";

pub const WINDOW_WIDTH_PX: i32 = 780;
pub const ASKPASS_WIDTH_PX: i32 = 480;

pub fn css() -> String {
    format!(
        r#"
window.blade-window {{
    background-color: {BG0};
    border: 1px solid {GOLD};
    border-radius: 0px;
}}

.blade-root {{
    background-color: {BG0};
}}

.blade-header {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 8px 14px;
}}

.blade-mono {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
}}

.blade-hud-tag {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
}}

.blade-hw-badge {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG1};
}}

button.blade-close-btn {{
    background-color: transparent;
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG1};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    min-height: 18px;
    min-width: 20px;
}}

button.blade-close-btn:hover {{
    border-color: {RED};
    color: {RED};
}}

/* Standby / Pending Restore status strip */
.blade-status-bar {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 7px 14px;
}}

.blade-status-warn {{
    background-color: #1c1610;
    border-bottom: 1px solid {AMBER};
}}

.blade-status-label {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG0};
}}

/* Live Telemetry Hero Dashboard (shown when active) */
.blade-hero {{
    background-color: #0f1615;
    border-bottom: 1px solid {GREEN};
    padding: 10px 14px;
}}

.blade-hero-paused {{
    background-color: #18140e;
    border-bottom: 1px solid {AMBER};
}}

.blade-hero-starting {{
    background-color: #11141b;
    border-bottom: 1px solid {CYAN};
}}

.blade-hero-bench {{
    background-color: #171410;
    border-bottom: 1px solid {GOLD};
}}

.blade-hero-hr {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 22px;
    font-weight: 700;
    color: {CYAN};
}}

.blade-hero-sub {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG1};
}}

.blade-sparkline {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 12px;
    letter-spacing: 0.5px;
    color: {CYAN};
}}

.blade-telemetry-line {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
}}

.blade-threads-line {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG0};
    background-color: {BG0};
    border: 1px solid {BG2};
    padding: 5px 8px;
}}

button.blade-ctrl-btn {{
    background-color: {BG1};
    background-image: none;
    border: 1px solid {CYAN};
    border-radius: 0px;
    color: {CYAN};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    padding: 3px 10px;
    min-height: 22px;
}}

button.blade-ctrl-btn:hover {{
    background-color: {CYAN};
    color: {BG0};
}}

button.blade-ctrl-btn-amber {{
    border-color: {AMBER};
    color: {AMBER};
}}

button.blade-ctrl-btn-amber:hover {{
    background-color: {AMBER};
    color: {BG0};
}}

button.blade-ctrl-btn-dim {{
    border-color: {BG2};
    color: {FG1};
}}

button.blade-ctrl-btn-dim:hover {{
    border-color: {GOLD};
    color: {GOLD};
    background-color: {BG1};
}}

button.blade-stop-btn {{
    background-color: #261416;
    background-image: none;
    border: 1px solid {RED};
    border-radius: 0px;
    color: {RED};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    padding: 3px 10px;
    min-height: 22px;
}}

button.blade-stop-btn:hover {{
    background-color: {RED};
    color: {BG0};
}}

/* Collapsible Live Log Viewer */
.blade-logs-box {{
    background-color: {BG_LOG};
    border-bottom: 1px solid {BG2};
    padding: 7px 14px;
}}

.blade-logs-text {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
}}

.blade-section {{
    background-color: {BG0};
    border-bottom: 1px solid {BG2};
    padding: 9px 14px;
}}

.blade-section-title {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    color: {GOLD};
    letter-spacing: 0.6px;
}}

button.blade-step-btn {{
    background-color: {BG1};
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG0};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 12px;
    font-weight: 700;
    padding: 3px 9px;
    min-width: 28px;
    min-height: 26px;
}}

button.blade-step-btn:hover {{
    border-color: {GOLD};
    color: {GOLD};
}}

button.blade-pill {{
    background-color: {BG1};
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG1};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    font-weight: 600;
    padding: 3px 0px;
    min-width: 34px;
    min-height: 26px;
}}

button.blade-pill:hover {{
    background-color: {BG2};
    color: {FG0};
}}

button.blade-pill-sweet {{
    color: {CYAN};
    border-color: #24383b;
}}

button.blade-pill-over {{
    color: {AMBER};
    border-color: #36291a;
}}

button.blade-pill-running {{
    border-bottom: 2px solid {GREEN};
}}

button.blade-pill-selected {{
    background-color: {BG_SEL};
    border: 1px solid {GOLD};
    color: {GOLD};
    font-weight: 700;
}}

button.blade-pill-selected:hover {{
    background-color: {BG_SEL};
    color: {GOLD};
}}

.blade-preview {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 8px 14px;
}}

.blade-core-map {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG0};
}}

.blade-meta-line {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
}}

.blade-actions {{
    background-color: {BG0};
    padding: 5px 10px;
}}

.blade-row {{
    background-color: transparent;
    border-left: 2px solid transparent;
    padding: 6px 10px;
    margin: 1px 0px;
}}

.blade-row:hover {{
    background-color: {BG1};
}}

.blade-row-selected {{
    background-color: {BG_SEL};
    border-left: 2px solid {GOLD};
}}

.blade-row-selected:hover {{
    background-color: {BG_SEL};
}}

.blade-row-tag {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    font-weight: 700;
    margin-right: 10px;
}}

.blade-row-title {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 12px;
    color: {FG0};
}}

.blade-row-selected .blade-row-title {{
    color: {GOLD};
}}

.blade-row-desc {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
    margin-left: 8px;
}}

.blade-options-bar {{
    background-color: {BG1};
    border-top: 1px solid {BG2};
    padding: 6px 14px;
}}

button.blade-opt-toggle {{
    background-color: transparent;
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG1};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    padding: 2px 8px;
    min-height: 22px;
}}

button.blade-opt-toggle:hover {{
    border-color: {FG1};
    color: {FG0};
}}

button.blade-opt-toggle-on {{
    background-color: {BG_SEL};
    border-color: {CYAN};
    color: {CYAN};
}}

.blade-toast {{
    background-color: #111917;
    border-top: 1px solid {GREEN};
    padding: 6px 14px;
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {GREEN};
}}

.blade-toast-err {{
    background-color: #221315;
    border-top: 1px solid {RED};
    color: {RED};
}}

.blade-footer {{
    background-color: {BG1};
    border-top: 1px solid {BG2};
    padding: 6px 14px;
}}

.blade-footer-text {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 10px;
    color: {FG1};
}}

/* Askpass specific styling */
.blade-askpass-body {{
    background-color: {BG0};
    padding: 12px 14px;
}}

.blade-askpass-prompt {{
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 11px;
    color: {FG0};
}}

.blade-askpass-inputbar {{
    background-color: {BG1};
    border: 1px solid {BG2};
    padding: 7px 10px;
}}

.blade-askpass-inputbar:focus-within {{
    border-color: {CYAN};
}}

passwordentry.blade-pw-entry,
passwordentry.blade-pw-entry > text {{
    background-color: transparent;
    background-image: none;
    border: none;
    outline: none;
    box-shadow: none;
    color: {FG0};
    caret-color: {CYAN};
    font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace;
    font-size: 13px;
    min-height: 24px;
}}
"#
    )
}
