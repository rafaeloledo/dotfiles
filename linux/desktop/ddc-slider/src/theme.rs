/// Semantic color roles for the shared brightness panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelRole {
    Background,
    Border,
    Title,
    Value,
    Hint,
    SliderTrack,
    SliderFill,
    SliderThumb,
    Stale,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub bg: String,
    pub border: String,
    pub fg: String,
    pub dim: String,
    pub accent: String,
    pub gold: String,
    pub critical: String,
}

use yorha_ui::palette::{BG1, BG2, CYAN, FG0, FG1, FONT_FAMILY, GOLD, RED};

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg: BG1.into(),
            border: BG2.into(),
            fg: FG0.into(),
            dim: FG1.into(),
            accent: CYAN.into(),
            gold: GOLD.into(),
            critical: RED.into(),
        }
    }
}

impl Theme {
    pub fn panel_color(&self, role: PanelRole) -> &str {
        match role {
            PanelRole::Background => &self.bg,
            PanelRole::Border => &self.border,
            PanelRole::Title => &self.fg,
            PanelRole::Value => &self.accent,
            PanelRole::Hint => &self.dim,
            PanelRole::SliderTrack => &self.dim,
            PanelRole::SliderFill => &self.accent,
            PanelRole::SliderThumb => &self.gold,
            PanelRole::Stale => &self.dim,
            PanelRole::Error => &self.critical,
        }
    }

    pub fn popup_css(&self) -> String {
        format!(
            r#"
window {{
    background-color: {bg};
    border: 1px solid {border};
    border-radius: 0;
}}
window:hover {{
    background-color: {bg};
}}
label {{
    font-family: {FONT_FAMILY};
    font-size: 13px;
    background-color: transparent;
    padding: 0;
    margin: 0;
    min-height: 18px;
}}
label:hover {{
    background-color: transparent;
}}
label.header,
label.slider,
label.hint {{
    color: {fg};
}}
"#,
            bg = self.panel_color(PanelRole::Background),
            border = self.panel_color(PanelRole::Border),
            fg = self.panel_color(PanelRole::Title),
        )
    }
}
