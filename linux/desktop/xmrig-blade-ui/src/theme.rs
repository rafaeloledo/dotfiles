/// YoRHa / NieR:Automata palette shared from `yorha-ui`.
pub use yorha_ui::palette::{
    AMBER, BG0, BG1, BG2, BG_SEL, CYAN, FG0, FG1, FG_DIM, FONT_FAMILY, GOLD, RED,
};
pub const BG_LOG: &str = "#08080b";
pub const GREEN: &str = "#7ec699";

pub const WINDOW_WIDTH_PX: i32 = 1170;
pub const ASKPASS_WIDTH_PX: i32 = 720;

pub fn css() -> String {
    format!(
        r#"
window.blade-window {{
    background-color: {BG0};
    border: 1px solid {GOLD};
    border-radius: 0px;
    font-family: {FONT_FAMILY};
}}

.blade-root {{
    background-color: {BG0};
}}

.blade-header {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 12px 22px;
}}

.blade-mono {{
    font-size: 25px;
}}

.blade-hud-tag {{
    font-size: 17px;
}}

.blade-hw-badge {{
    font-size: 17px;
    color: {FG1};
}}

button.blade-close-btn {{
    background-color: transparent;
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG1};
    font-size: 15px;
    font-weight: 700;
    padding: 2px 9px;
    min-height: 27px;
    min-width: 30px;
}}

button.blade-close-btn:hover {{
    border-color: {RED};
    color: {RED};
}}

/* Standby / Pending Restore status strip */
.blade-status-bar {{
    background-color: {BG1};
    border-bottom: 1px solid {BG2};
    padding: 11px 22px;
}}

.blade-status-warn {{
    background-color: #1c1610;
    border-bottom: 1px solid {AMBER};
}}

.blade-status-label {{
    font-size: 17px;
    color: {FG0};
}}

/* Live Telemetry Hero Dashboard (shown when active) */
.blade-hero {{
    background-color: #0f1615;
    border-bottom: 1px solid {GREEN};
    padding: 15px 22px;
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
    font-size: 33px;
    font-weight: 700;
    color: {CYAN};
}}

.blade-hero-sub {{
    font-size: 17px;
    color: {FG1};
}}

.blade-sparkline {{
    font-size: 18px;
    letter-spacing: 0.8px;
    color: {CYAN};
}}

.blade-telemetry-line {{
    font-size: 15px;
    color: {FG1};
}}

.blade-threads-line {{
    font-size: 15px;
    color: {FG0};
    background-color: {BG0};
    border: 1px solid {BG2};
    padding: 8px 12px;
}}

button.blade-ctrl-btn {{
    background-color: {BG1};
    background-image: none;
    border: 1px solid {CYAN};
    border-radius: 0px;
    color: {CYAN};
    font-size: 15px;
    font-weight: 700;
    padding: 5px 15px;
    min-height: 33px;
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
    font-size: 15px;
    font-weight: 700;
    padding: 5px 15px;
    min-height: 33px;
}}

button.blade-stop-btn:hover {{
    background-color: {RED};
    color: {BG0};
}}

/* Collapsible Live Log Viewer */
.blade-logs-box {{
    background-color: {BG_LOG};
    border-bottom: 1px solid {BG2};
    padding: 11px 22px;
}}

.blade-logs-text {{
    font-size: 15px;
    color: {FG1};
}}

.blade-section {{
    background-color: {BG0};
    border-bottom: 1px solid {BG2};
    padding: 14px 22px;
}}

.blade-section-title {{
    font-size: 15px;
    font-weight: 700;
    color: {GOLD};
    letter-spacing: 0.9px;
}}

button.blade-step-btn {{
    background-color: {BG1};
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG0};
    font-size: 18px;
    font-weight: 700;
    padding: 5px 14px;
    min-width: 42px;
    min-height: 39px;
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
    font-size: 17px;
    font-weight: 600;
    padding: 5px 0px;
    min-width: 51px;
    min-height: 39px;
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
    padding: 12px 22px;
}}

.blade-core-map {{
    font-size: 17px;
    color: {FG0};
}}

.blade-meta-line {{
    font-size: 15px;
    color: {FG1};
}}

.blade-actions {{
    background-color: {BG0};
    padding: 8px 14px;
}}

.blade-row {{
    background-color: transparent;
    border-left: 2px solid transparent;
    padding: 10px 14px;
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
    font-size: 15px;
    font-weight: 700;
    margin-right: 14px;
}}

.blade-row-title {{
    font-size: 20px;
    color: {FG0};
}}

.blade-row-selected .blade-row-title {{
    color: {GOLD};
}}

.blade-row-desc {{
    font-size: 15px;
    color: {FG1};
    margin-left: 12px;
}}

.blade-options-bar {{
    background-color: {BG1};
    border-top: 1px solid {BG2};
    padding: 10px 22px;
}}

button.blade-opt-toggle {{
    background-color: transparent;
    background-image: none;
    border: 1px solid {BG2};
    border-radius: 0px;
    color: {FG1};
    font-size: 15px;
    padding: 4px 12px;
    min-height: 33px;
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
    padding: 10px 22px;
    font-size: 17px;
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
    padding: 10px 22px;
}}

.blade-footer-text {{
    font-size: 15px;
    color: {FG1};
}}

/* Askpass specific styling */
.blade-askpass-body {{
    background-color: {BG0};
    padding: 18px 22px;
}}

.blade-askpass-prompt {{
    font-size: 17px;
    color: {FG0};
}}

.blade-askpass-inputbar {{
    background-color: {BG1};
    border: 1px solid {BG2};
    padding: 11px 16px;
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
    font-size: 22px;
    min-height: 36px;
}}
"#
    )
}
