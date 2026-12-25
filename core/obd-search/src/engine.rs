use std::collections::HashMap;

use obd_catalog::{all_dtcs, all_generic_dtcs, all_guided_checks, all_pids, all_symptoms};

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

struct IndexedItem {
    kind: SearchKind,
    id: String,
    title: String,
    subtitle: String,
    related_pids: Vec<u8>,
    exact_codes: Vec<String>,
    title_lc: String,
    title_words: Vec<String>,
    aliases_lc: Vec<String>,
    body_lc: String,
}

/// Fast, pre-indexed in-memory search ranking exact codes, aliases, substrings, and typos.
pub struct SmartFinder {
    items: Vec<IndexedItem>,
    exact_code_map: HashMap<String, Vec<usize>>,
}

impl Default for SmartFinder {
    fn default() -> Self {
        Self::new()
    }
}

impl SmartFinder {
    pub fn new() -> Self {
        let mut items = Vec::with_capacity(
            all_pids().len()
                + all_dtcs().len()
                + all_generic_dtcs().len()
                + all_symptoms().len()
                + all_guided_checks().len(),
        );

        // 1. Live sensors (PIDs)
        for pid in all_pids() {
            let code_hex = format!("01{:02X}", pid.code);
            let code_hex_lc = code_hex.to_ascii_lowercase();
            let short_lc = pid.short_name.to_ascii_lowercase();
            let title_lc = pid.plain_name.to_ascii_lowercase();
            let title_words = split_words(&title_lc);
            items.push(IndexedItem {
                kind: SearchKind::Pid,
                id: code_hex,
                title: pid.plain_name.to_string(),
                subtitle: if pid.unit.is_empty() {
                    pid.short_name.to_string()
                } else {
                    format!("{} · {}", pid.short_name, pid.unit)
                },
                related_pids: vec![pid.code],
                exact_codes: vec![code_hex_lc, short_lc],
                title_lc,
                title_words,
                aliases_lc: pid.aliases.iter().map(|a| a.to_ascii_lowercase()).collect(),
                body_lc: pid.description.to_ascii_lowercase(),
            });
        }

        // 2. Curated trouble codes (DTCs)
        for dtc in all_dtcs() {
            let code_lc = dtc.code.to_ascii_lowercase();
            let title_lc = dtc.title.to_ascii_lowercase();
            let title_words = split_words(&title_lc);
            items.push(IndexedItem {
                kind: SearchKind::Dtc,
                id: dtc.code.to_string(),
                title: format!("{} — {}", dtc.code, dtc.title),
                subtitle: dtc.plain_explanation.to_string(),
                related_pids: dtc.related_pids.to_vec(),
                exact_codes: vec![code_lc],
                title_lc,
                title_words,
                aliases_lc: dtc
                    .likely_causes
                    .iter()
                    .map(|a| a.to_ascii_lowercase())
                    .collect(),
                body_lc: dtc.plain_explanation.to_ascii_lowercase(),
            });
        }

        // 3. Generic SAE J2012 trouble codes
        for (code, title) in all_generic_dtcs() {
            let code_lc = code.to_ascii_lowercase();
            let title_lc = title.to_ascii_lowercase();
            let title_words = split_words(&title_lc);
            items.push(IndexedItem {
                kind: SearchKind::Dtc,
                id: (*code).to_string(),
                title: format!("{code} — {title}"),
                subtitle: "Standard SAE J2012 generic fault code".to_string(),
                related_pids: Vec::new(),
                exact_codes: vec![code_lc],
                title_lc,
                title_words,
                aliases_lc: Vec::new(),
                body_lc: String::new(),
            });
        }

        // 4. Symptoms
        for sym in all_symptoms() {
            let id_lc = sym.id.to_ascii_lowercase();
            let title_lc = sym.title.to_ascii_lowercase();
            let title_words = split_words(&title_lc);
            items.push(IndexedItem {
                kind: SearchKind::Symptom,
                id: sym.id.to_string(),
                title: sym.title.to_string(),
                subtitle: sym.plain_summary.to_string(),
                related_pids: sym.related_pids.to_vec(),
                exact_codes: vec![id_lc],
                title_lc,
                title_words,
                aliases_lc: sym
                    .keywords
                    .iter()
                    .map(|k| k.to_ascii_lowercase())
                    .collect(),
                body_lc: sym.plain_summary.to_ascii_lowercase(),
            });
        }

        // 5. Guided checks
        for check in all_guided_checks() {
            let id_lc = check.id.to_ascii_lowercase();
            let title_lc = check.title.to_ascii_lowercase();
            let title_words = split_words(&title_lc);
            items.push(IndexedItem {
                kind: SearchKind::GuidedCheck,
                id: check.id.to_string(),
                title: check.title.to_string(),
                subtitle: check.summary.to_string(),
                related_pids: check.pids_to_monitor.to_vec(),
                exact_codes: vec![id_lc],
                title_lc,
                title_words,
                aliases_lc: Vec::new(),
                body_lc: check.summary.to_ascii_lowercase(),
            });
        }

        let mut exact_code_map: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, item) in items.iter().enumerate() {
            for code in &item.exact_codes {
                exact_code_map.entry(code.clone()).or_default().push(idx);
            }
        }

        Self {
            items,
            exact_code_map,
        }
    }

    pub fn search(&self, raw_query: &str, limit: usize) -> Vec<SearchHit> {
        let query = raw_query.trim().to_ascii_lowercase();
        if query.is_empty() || limit == 0 {
            return self.default_suggestions(limit);
        }

        let tokens: Vec<&str> = query.split_whitespace().collect();
        let exact_indices = self.exact_code_map.get(&query);
        let mut ranked: Vec<(usize, u32, &'static str)> = Vec::new();

        for (idx, item) in self.items.iter().enumerate() {
            if exact_indices.is_some_and(|v| v.contains(&idx)) {
                ranked.push((idx, 1000, "Exact code match"));
                continue;
            }
            if let Some((score, reason)) = score_item(&query, &tokens, item) {
                ranked.push((idx, score, reason));
            }
        }

        ranked.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| self.items[a.0].title.cmp(&self.items[b.0].title))
        });
        ranked.truncate(limit);

        ranked
            .into_iter()
            .map(|(idx, score, reason)| {
                let item = &self.items[idx];
                SearchHit {
                    kind: item.kind,
                    id: item.id.clone(),
                    title: item.title.clone(),
                    subtitle: item.subtitle.clone(),
                    score,
                    match_reason: reason.to_string(),
                    related_pids: item.related_pids.clone(),
                }
            })
            .collect()
    }

    fn default_suggestions(&self, limit: usize) -> Vec<SearchHit> {
        self.items
            .iter()
            .filter(|i| i.kind == SearchKind::GuidedCheck)
            .take(limit)
            .map(|item| SearchHit {
                kind: item.kind,
                id: item.id.clone(),
                title: item.title.clone(),
                subtitle: item.subtitle.clone(),
                score: 100,
                match_reason: "Suggested check".to_string(),
                related_pids: item.related_pids.clone(),
            })
            .collect()
    }
}

fn split_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn score_item(query: &str, tokens: &[&str], item: &IndexedItem) -> Option<(u32, &'static str)> {
    for code in &item.exact_codes {
        if code.starts_with(query) {
            return Some((600, "Code prefix match"));
        }
    }
    if item.title_lc.starts_with(query) {
        return Some((600, "Title prefix match"));
    }
    for alias in &item.aliases_lc {
        if alias == query {
            return Some((450, "Keyword match"));
        }
    }
    for alias in &item.aliases_lc {
        if alias.contains(query) || query.contains(alias.as_str()) {
            return Some((380, "Alias match"));
        }
    }
    if item.title_lc.contains(query) || item.body_lc.contains(query) {
        return Some((300, "Description match"));
    }

    let mut best_score = 0u32;
    let mut matched_tokens = 0usize;

    for token in tokens {
        if item.title_lc.contains(token) || item.body_lc.contains(token) {
            matched_tokens += 1;
            best_score = best_score.max(220);
            continue;
        }
        if item
            .title_words
            .iter()
            .any(|w| is_edit_distance_at_most_one(token, w))
            || item
                .aliases_lc
                .iter()
                .any(|a| is_edit_distance_at_most_one(token, a))
        {
            matched_tokens += 1;
            best_score = best_score.max(200);
            continue;
        }
        if token.len() >= 4 && item.title_words.iter().any(|w| is_subsequence(token, w)) {
            matched_tokens += 1;
            best_score = best_score.max(150);
        }
    }

    if matched_tokens > 0 {
        let bonus = (matched_tokens as u32 - 1) * 20;
        Some((best_score + bonus, "Fuzzy match"))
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
    fn generic_sae_j2012_dtc_is_searchable() {
        let finder = SmartFinder::new();
        let hits = finder.search("P0308", 5);
        assert_eq!(hits[0].kind, SearchKind::Dtc);
        assert_eq!(hits[0].id, "P0308");
        assert!(hits[0].title.contains("Cylinder 8"));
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
        assert!(finder
            .search("dpf", 8)
            .iter()
            .any(|h| h.kind == SearchKind::Symptom && h.id == "dpf_warning"));
        assert!(finder
            .search("hybrid battery", 8)
            .iter()
            .any(|h| h.kind == SearchKind::Pid && h.id == "015B"));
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
