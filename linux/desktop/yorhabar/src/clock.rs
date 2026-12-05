use crate::config::ClockConfig;
use chrono::{Datelike, Local, NaiveDate};

pub fn format_now(cfg: &ClockConfig) -> String {
    Local::now().format(&cfg.format).to_string()
}

/// Render a YoRHa-styled Pango monospace calendar for the current month.
pub fn calendar_tooltip_pango(cfg: &ClockConfig) -> String {
    let today = Local::now().date_naive();
    render_month_pango(
        today.year(),
        today.month(),
        today.day(),
        &cfg.calendar_month_color,
        &cfg.calendar_weekday_color,
        &cfg.calendar_today_color,
    )
}

fn render_month_pango(
    year: i32,
    month: u32,
    today_day: u32,
    month_color: &str,
    weekday_color: &str,
    today_color: &str,
) -> String {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let month_name = first.format("%B %Y").to_string();

    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    let days_in_month = (next_month - first).num_days() as u32;
    let first_wd = first.weekday().num_days_from_sunday() as usize;

    let mut out = String::with_capacity(512);
    out.push_str("<tt><small>");
    out.push_str(&format!(
        "<span color=\"{month_color}\"><b>{month_name:^20}</b></span>\n"
    ));
    out.push_str(&format!(
        "<span color=\"{weekday_color}\">Su Mo Tu We Th Fr Sa</span>\n"
    ));

    for _ in 0..first_wd {
        out.push_str("   ");
    }

    let mut col = first_wd;
    for day in 1..=days_in_month {
        if day == today_day {
            out.push_str(&format!(
                "<span color=\"{today_color}\"><b>{day:2}</b></span>"
            ));
        } else {
            out.push_str(&format!("{day:2}"));
        }
        col += 1;
        if col == 7 {
            if day < days_in_month {
                out.push('\n');
            }
            col = 0;
        } else if day < days_in_month {
            out.push(' ');
        }
    }

    out.push_str("</small></tt>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_contains_today_and_header() {
        let cal = render_month_pango(2026, 11, 28, "#c8a86a", "#808090", "#4fc8c8");
        assert!(cal.contains("November 2026"));
        assert!(cal.contains("<b>28</b>"));
        assert!(cal.contains("Su Mo Tu We Th Fr Sa"));
    }
}
