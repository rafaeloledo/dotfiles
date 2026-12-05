use crate::history::{Candidate, SourceKind};
use crate::theme::CYAN;

#[derive(Debug, Clone)]
pub struct MatchResult {
    pub candidate_idx: usize,
    pub score: i64,
    pub matched_chars: Vec<usize>,
}

/// Find the best Fish-style prefix autosuggestion for the current input.
/// Prioritizes recent History -> Script -> Alias -> Binary.
pub fn best_ghost_completion<'a>(query: &str, candidates: &'a [Candidate]) -> Option<&'a str> {
    if query.is_empty() {
        return None;
    }

    // 1. Exact-case prefix match (candidates are already ordered History(recent) -> Script -> Alias -> Binary)
    if let Some(cand) = candidates
        .iter()
        .find(|c| c.command.len() > query.len() && c.command.starts_with(query))
    {
        return Some(&cand.command);
    }

    // 2. Case-insensitive prefix fallback (only if query is all lowercase)
    if !query.chars().any(|c| c.is_uppercase()) {
        let q_lower = query.to_lowercase();
        if let Some(cand) = candidates
            .iter()
            .find(|c| c.command_lower.len() > q_lower.len() && c.command_lower.starts_with(&q_lower))
        {
            return Some(&cand.command);
        }
    }

    None
}

/// Extract the ghost suffix after `query` (safe for UTF-8 char boundaries).
pub fn ghost_suffix<'a>(query: &str, full: &'a str) -> Option<&'a str> {
    let q_chars = query.chars().count();
    let f_chars = full.chars().count();
    if q_chars == 0 || f_chars <= q_chars {
        return None;
    }
    let byte_idx = full.char_indices().nth(q_chars).map(|(i, _)| i)?;
    Some(&full[byte_idx..])
}

/// Accept one word (token + trailing separator) from a ghost suggestion, like Fish's Alt+F / Ctrl+Right.
pub fn accept_next_word(query: &str, full: &str) -> String {
    let Some(suffix) = ghost_suffix(query, full) else {
        return query.to_string();
    };
    let mut take_bytes = 0usize;
    let mut seen_non_sep = false;
    for (idx, ch) in suffix.char_indices() {
        let is_sep = ch.is_whitespace() || matches!(ch, '/' | '-' | '_' | '=' | ':');
        if is_sep {
            if seen_non_sep {
                break;
            }
            take_bytes = idx + ch.len_utf8();
        } else {
            seen_non_sep = true;
            take_bytes = idx + ch.len_utf8();
        }
    }
    if take_bytes == 0 {
        return full.to_string();
    }
    let mut out = String::with_capacity(query.len() + take_bytes);
    out.push_str(query);
    out.push_str(&suffix[..take_bytes]);
    out
}

/// Rank candidates against `query`. When `query` is empty, returns the most recent history entries.
pub fn rank_candidates(query: &str, candidates: &[Candidate], limit: usize) -> (Vec<MatchResult>, usize) {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        let mut out = Vec::with_capacity(limit);
        let mut total = 0usize;
        for (idx, cand) in candidates.iter().enumerate() {
            if cand.kind == SourceKind::History || total < limit {
                total += 1;
                if out.len() < limit {
                    out.push(MatchResult {
                        candidate_idx: idx,
                        score: 0,
                        matched_chars: Vec::new(),
                    });
                }
            }
        }
        return (out, candidates.len());
    }

    let case_sensitive = trimmed.chars().any(|c| c.is_uppercase());
    let query_chars: Vec<char> = if case_sensitive {
        trimmed.chars().collect()
    } else {
        trimmed.to_lowercase().chars().collect()
    };

    let mut matches: Vec<MatchResult> = Vec::new();

    for (idx, cand) in candidates.iter().enumerate() {
        let target_str = if case_sensitive {
            cand.command.as_str()
        } else {
            cand.command_lower.as_str()
        };

        if let Some((mut score, positions)) = fuzzy_score(&query_chars, target_str) {
            // Prefix & contiguous substring bonuses
            if cand.command.starts_with(trimmed) {
                score += 220;
            } else if !case_sensitive && cand.command_lower.starts_with(&trimmed.to_lowercase()) {
                score += 170;
            } else if target_str.contains(&query_chars.iter().collect::<String>()) {
                score += 75;
            }

            // Source & frecency bonus
            score += cand.kind.priority_bonus();
            if cand.kind == SourceKind::History {
                let recency_bonus = 140i64.saturating_sub((cand.recency_rank as i64) / 2).max(0);
                let freq_bonus = ((cand.count as f64).ln_1p() * 24.0) as i64;
                score += recency_bonus + freq_bonus;
            }

            // Mild length penalty so crisp commands beat sprawling one-liners
            score -= (cand.command.len() as i64).min(120) / 3;

            matches.push(MatchResult {
                candidate_idx: idx,
                score,
                matched_chars: positions,
            });
        }
    }

    let total_matched = matches.len();
    matches.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.candidate_idx.cmp(&b.candidate_idx))
    });
    matches.truncate(limit);
    (matches, total_matched)
}

/// Subsequence fuzzy scorer returning `(score, matched_char_indices)`.
/// Picks a greedy-with-boundary-preference subsequence, favoring word boundaries & consecutive runs.
fn fuzzy_score(query: &[char], target: &str) -> Option<(i64, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }

    let target_chars: Vec<char> = target.chars().collect();
    if query.len() > target_chars.len() {
        return None;
    }

    // Fast rejection pass: verify subsequence exists at all.
    let mut qi = 0;
    for &tc in &target_chars {
        if tc == query[qi] {
            qi += 1;
            if qi == query.len() {
                break;
            }
        }
    }
    if qi < query.len() {
        return None;
    }

    // Find best starting occurrence for query[0], preferring word boundaries or contiguous match.
    let mut best: Option<(i64, Vec<usize>)> = None;

    for start in 0..target_chars.len() {
        if target_chars[start] != query[0] {
            continue;
        }
        // Only explore boundary starts after the first occurrence to keep matching O(N) fast.
        if best.is_some() && !is_boundary(&target_chars, start) {
            continue;
        }

        let mut positions = Vec::with_capacity(query.len());
        positions.push(start);
        let mut t_idx = start + 1;
        let mut ok = true;

        for &qc in &query[1..] {
            // Prefer immediate consecutive match; else earliest boundary match; else earliest match.
            let mut found = None;
            let mut boundary_found = None;
            for j in t_idx..target_chars.len() {
                if target_chars[j] == qc {
                    if j == t_idx {
                        found = Some(j);
                        break;
                    }
                    if found.is_none() {
                        found = Some(j);
                    }
                    if boundary_found.is_none() && is_boundary(&target_chars, j) {
                        boundary_found = Some(j);
                        break;
                    }
                }
            }
            let chosen = match (found, boundary_found) {
                (Some(f), _) if f == t_idx => f,
                (_, Some(b)) => b,
                (Some(f), None) => f,
                (None, None) => {
                    ok = false;
                    break;
                }
            };
            positions.push(chosen);
            t_idx = chosen + 1;
        }

        if !ok {
            continue;
        }

        let mut score: i64 = 0;
        let mut prev: Option<usize> = None;
        for &pos in &positions {
            score += 14;
            if is_boundary(&target_chars, pos) {
                score += 28;
            }
            if pos == 0 {
                score += 24;
            }
            if let Some(p) = prev {
                if pos == p + 1 {
                    score += 24;
                } else {
                    let gap = (pos - p - 1) as i64;
                    score -= gap.min(12) * 2;
                }
            } else {
                score -= (pos as i64).min(20);
            }
            prev = Some(pos);
        }

        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, positions));
        }
    }

    best
}

fn is_boundary(chars: &[char], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    matches!(chars[idx - 1], ' ' | '\t' | '/' | '-' | '_' | '.' | ':' | '=')
}

pub fn escape_pango(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Format command text as Pango markup with matched characters highlighted in bold cyan.
pub fn highlight_pango(text: &str, matched_chars: &[usize]) -> String {
    if matched_chars.is_empty() {
        return escape_pango(text);
    }

    let mut out = String::with_capacity(text.len() + matched_chars.len() * 44);
    let mut mi = 0;
    let mut in_span = false;

    for (ci, ch) in text.chars().enumerate() {
        let is_match = mi < matched_chars.len() && matched_chars[mi] == ci;
        if is_match {
            mi += 1;
            if !in_span {
                out.push_str(&format!("<span foreground=\"{CYAN}\" weight=\"bold\">"));
                in_span = true;
            }
        } else if in_span {
            out.push_str("</span>");
            in_span = false;
        }

        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    if in_span {
        out.push_str("</span>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_candidates() -> Vec<Candidate> {
        vec![
            Candidate::new("git checkout main".into(), SourceKind::History, 5, 300, 0),
            Candidate::new("git status".into(), SourceKind::History, 10, 200, 1),
            Candidate::new("systemctl --user restart mako".into(), SourceKind::History, 2, 100, 2),
            Candidate::new("monitor-brightness".into(), SourceKind::Script, 0, 0, usize::MAX),
            Candidate::new("gst".into(), SourceKind::Alias, 0, 0, usize::MAX),
            Candidate::new("ghostty".into(), SourceKind::Binary, 0, 0, usize::MAX),
        ]
    }

    #[test]
    fn ghost_completion_prefers_recent_history_prefix() {
        let cands = sample_candidates();
        assert_eq!(best_ghost_completion("git ", &cands), Some("git checkout main"));
        assert_eq!(best_ghost_completion("git s", &cands), Some("git status"));
        assert_eq!(best_ghost_completion("mon", &cands), Some("monitor-brightness"));
        assert_eq!(best_ghost_completion("zzzz", &cands), None);
    }

    #[test]
    fn accept_next_word_steps_cleanly() {
        assert_eq!(
            accept_next_word("git ", "git checkout main"),
            "git checkout"
        );
        assert_eq!(
            accept_next_word("git checkout", "git checkout main"),
            "git checkout main"
        );
    }

    #[test]
    fn fuzzy_ranking_matches_subsequence_and_highlights() {
        let cands = sample_candidates();
        let (matches, total) = rank_candidates("sysrm", &cands, 8);
        assert_eq!(total, 1);
        assert_eq!(cands[matches[0].candidate_idx].command, "systemctl --user restart mako");
        let pango = highlight_pango(&cands[matches[0].candidate_idx].command, &matches[0].matched_chars);
        assert!(pango.contains("<span foreground="));
    }
}

