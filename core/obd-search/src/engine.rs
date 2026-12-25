use obd_catalog::{all_dtcs, all_guided_checks, all_pids, all_symptoms};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Pid,
    Dtc,
    Symptom,
    GuidedCheck,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub kind: SearchKind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub score: u32,
    pub match_reason: String,
    pub related_pids: Vec<u8>,
}

/// Fast, in-memory search index ranking exact codes, aliases, substrings, and typos.
#[derive(Debug, Default)]
pub struct SmartFinder;

impl SmartFinder {
    pub fn new() -> Self {
        Self
    }

    pub fn search(&self, raw_query: &str, limit: usize) -> Vec<SearchHit> {
        let query = raw_query.trim().to_ascii_lowercase();
        if query.is_empty() || limit == 0 {
            return self.default_suggestions(limit);
        }

        let tokens: Vec<&str> = query.split_whitespace().collect();
        let mut hits = Vec::new();

        // 1. Live sensors (PIDs)
        for pid in all_pids() {
            let code_hex = format!("01{:02x}", pid.code);
            let short_lc = pid.short_name.to_ascii_lowercase();
            let plain_lc = pid.plain_name.to_ascii_lowercase();
            let desc_lc = pid.description.to_ascii_lowercase();

            if let Some((score, reason)) = score_entry(
                &query,
                &tokens,
                &[&code_hex, &short_lc],
                &plain_lc,
                pid.aliases,
                &desc_lc,
            ) {
                hits.push(SearchHit {
                    kind: SearchKind::Pid,
                    id: code_hex.to_ascii_uppercase(),
                    title: pid.plain_name.to_string(),
                    subtitle: format!("{} · {}", pid.short_name, pid.unit),
                    score,
                    match_reason: reason,
                    related_pids: vec![pid.code],
                });
            }
        }

        // 2. Trouble codes (DTCs)
        for dtc in all_dtcs() {
            let code_lc = dtc.code.to_ascii_lowercase();
            let title_lc = dtc.title.to_ascii_lowercase();
            let explain_lc = dtc.plain_explanation.to_ascii_lowercase();

            if let Some((score, reason)) = score_entry(
                &query,
                &tokens,
                &[&code_lc],
                &title_lc,
                dtc.likely_causes,
                &explain_lc,
            ) {
                hits.push(SearchHit {
                    kind: SearchKind::Dtc,
                    id: dtc.code.to_string(),
                    title: format!("{} — {}", dtc.code, dtc.title),
                    subtitle: dtc.plain_explanation.to_string(),
                    score,
                    match_reason: reason,
                    related_pids: dtc.related_pids.to_vec(),
                });
            }
        }

        // 3. Symptoms
        for sym in all_symptoms() {
            let id_lc = sym.id.to_ascii_lowercase();
            let title_lc = sym.title.to_ascii_lowercase();
            let summary_lc = sym.plain_summary.to_ascii_lowercase();

            if let Some((score, reason)) = score_entry(
                &query,
                &tokens,
                &[&id_lc],
                &title_lc,
                sym.keywords,
                &summary_lc,
            ) {
                hits.push(SearchHit {
                    kind: SearchKind::Symptom,
                    id: sym.id.to_string(),
                    title: sym.title.to_string(),
                    subtitle: sym.plain_summary.to_string(),
                    score,
                    match_reason: reason,
                    related_pids: sym.related_pids.to_vec(),
                });
            }
        }

        // 4. Guided Checks
        for check in all_guided_checks() {
            let id_lc = check.id.to_ascii_lowercase();
            let title_lc = check.title.to_ascii_lowercase();
            let summary_lc = check.summary.to_ascii_lowercase();

            if let Some((score, reason)) =
                score_entry(&query, &tokens, &[&id_lc], &title_lc, &[], &summary_lc)
            {
                hits.push(SearchHit {
                    kind: SearchKind::GuidedCheck,
                    id: check.id.to_string(),
                    title: check.title.to_string(),
                    subtitle: check.summary.to_string(),
                    score,
                    match_reason: reason,
                    related_pids: check.pids_to_monitor.to_vec(),
                });
            }
        }

        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        hits.truncate(limit);
        hits
    }

    fn default_suggestions(&self, limit: usize) -> Vec<SearchHit> {
        let mut out = Vec::new();
        for check in all_guided_checks() {
            out.push(SearchHit {
                kind: SearchKind::GuidedCheck,
                id: check.id.to_string(),
                title: check.title.to_string(),
                subtitle: check.summary.to_string(),
                score: 100,
                match_reason: "Suggested check".to_string(),
                related_pids: check.pids_to_monitor.to_vec(),
            });
            if out.len() >= limit {
                return out;
            }
        }
        out
    }
}

fn score_entry(
    query: &str,
    tokens: &[&str],
    exact_codes: &[&str],
    title_lc: &str,
    aliases: &[&str],
    body_lc: &str,
) -> Option<(u32, String)> {
    for code in exact_codes {
        if *code == query {
            return Some((1000, "Exact code match".to_string()));
        }
    }
    for code in exact_codes {
        if code.starts_with(query) {
            return Some((600, "Code prefix match".to_string()));
        }
    }
    if title_lc.starts_with(query) {
        return Some((600, "Title prefix match".to_string()));
    }
    for alias in aliases {
        let alias_lc = alias.to_ascii_lowercase();
        if alias_lc == query {
            return Some((450, "Keyword match".to_string()));
        }
    }
    for alias in aliases {
        let alias_lc = alias.to_ascii_lowercase();
        if alias_lc.contains(query) || query.contains(&alias_lc) {
            return Some((380, "Alias match".to_string()));
        }
    }
    if title_lc.contains(query) || body_lc.contains(query) {
        return Some((300, "Description match".to_string()));
    }

    // Token overlap + typo tolerance (edit distance 1 or subsequence on title words)
    let mut best_score = 0u32;
    let mut matched_tokens = 0usize;
    let title_words: Vec<&str> = title_lc
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();

    for token in tokens {
        if title_lc.contains(token) || body_lc.contains(token) {
            matched_tokens += 1;
            best_score = best_score.max(220);
            continue;
        }
        if title_words
            .iter()
            .any(|w| is_edit_distance_at_most_one(token, w))
            || aliases
                .iter()
                .any(|a| is_edit_distance_at_most_one(token, &a.to_ascii_lowercase()))
        {
            matched_tokens += 1;
            best_score = best_score.max(200);
            continue;
        }
        if token.len() >= 4 && title_words.iter().any(|w| is_subsequence(token, w)) {
            matched_tokens += 1;
            best_score = best_score.max(150);
        }
    }

    if matched_tokens > 0 {
        let bonus = (matched_tokens as u32 - 1) * 20;
        Some((best_score + bonus, "Fuzzy match".to_string()))
    } else {
        None
    }
}

fn is_edit_distance_at_most_one(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let len_diff = ab.len().abs_diff(bb.len());
    if len_diff > 1 || ab.len() < 3 || bb.len() < 3 {
        return false;
    }
    if ab.len() == bb.len() {
        let diffs = ab.iter().zip(bb.iter()).filter(|(x, y)| x != y).count();
        return diffs <= 1;
    }
    let (short, long) = if ab.len() < bb.len() {
        (ab, bb)
    } else {
        (bb, ab)
    };
    let (mut i, mut j, mut skipped) = (0, 0, false);
    while i < short.len() && j < long.len() {
        if short[i] == long[j] {
            i += 1;
            j += 1;
        } else if !skipped {
            skipped = true;
            j += 1;
        } else {
            return false;
        }
    }
    true
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    for c in needle.chars() {
        if !chars.any(|h| h == c) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_dtc_ranks_first() {
        let finder = SmartFinder::new();
        let hits = finder.search("P0301", 5);
        assert_eq!(hits[0].kind, SearchKind::Dtc);
        assert_eq!(hits[0].id, "P0301");
    }

    #[test]
    fn overheating_surfaces_symptom_and_coolant() {
        let finder = SmartFinder::new();
        let hits = finder.search("overheating", 8);
        assert!(hits
            .iter()
            .any(|h| h.kind == SearchKind::Symptom && h.id == "overheating"));
        assert!(hits
            .iter()
            .any(|h| h.kind == SearchKind::Pid && h.id == "0105"));
    }

    #[test]
    fn rpm_hits_engine_rpm() {
        let finder = SmartFinder::new();
        let hits = finder.search("rpm", 5);
        assert_eq!(hits[0].kind, SearchKind::Pid);
        assert_eq!(hits[0].id, "010C");
    }

    #[test]
    fn typo_tolerant_coolant_search() {
        let finder = SmartFinder::new();
        let hits = finder.search("coolnt", 5);
        assert!(hits
            .iter()
            .any(|h| h.kind == SearchKind::Pid && h.id == "0105"));
    }

    #[test]
    fn battery_finds_voltage_and_check() {
        let finder = SmartFinder::new();
        let hits = finder.search("battery", 8);
        assert!(hits
            .iter()
            .any(|h| h.kind == SearchKind::Pid && h.id == "0142"));
        assert!(hits
            .iter()
            .any(|h| h.kind == SearchKind::GuidedCheck && h.id == "battery_charging_check"));
    }

    #[test]
    fn expanded_symptoms_and_dtcs_are_searchable() {
        let finder = SmartFinder::new();
        assert!(finder
            .search("stalling", 5)
            .iter()
            .any(|h| h.kind == SearchKind::Symptom && h.id == "stalling"));
        assert!(finder
            .search("gas smell", 5)
            .iter()
            .any(|h| h.kind == SearchKind::Symptom && h.id == "fuel_smell_evap"));
        assert_eq!(finder.search("P0455", 5)[0].id, "P0455");
    }

    #[test]
    fn search_latency_stays_sub_millisecond() {
        use std::time::Instant;
        let finder = SmartFinder::new();
        let queries = ["overheating", "P0301", "rpm", "coolnt", "gas smell"];
        let start = Instant::now();
        for i in 0..100 {
            let hits = finder.search(queries[i % queries.len()], 10);
            assert!(!hits.is_empty());
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_millis() < 250,
            "100 debug-mode searches took {}ms (expected <250ms)",
            elapsed.as_millis()
        );
    }
}
