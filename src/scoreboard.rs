//! Primitive CSV scoreboard stored next to the game binary, plus the last
//! entered player name (used to prefill the name form on this device).
//!
//! Files (in the directory of the running executable):
//! - `scores.csv`   — one `name,score` row per player, best score per name,
//!   sorted descending, capped at [`MAX_ENTRIES`].
//! - `last_name.txt` — most recently entered name on this device.

use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_ENTRIES: usize = 10;
pub const MAX_NAME_LEN: usize = 12;
pub const SCORES_FILE: &str = "scores.csv";
pub const LAST_NAME_FILE: &str = "last_name.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreEntry {
    pub name: String,
    pub score: i32,
}

/// Directory containing the running executable ("same binary directory").
pub fn binary_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn scores_path() -> PathBuf {
    binary_dir().join(SCORES_FILE)
}

pub fn last_name_path() -> PathBuf {
    binary_dir().join(LAST_NAME_FILE)
}

/// Load the scoreboard CSV; missing/corrupt file yields an empty board.
pub fn load_scores(path: &Path) -> Vec<ScoreEntry> {
    fs::read_to_string(path)
        .map(|text| parse_scores(&text))
        .unwrap_or_default()
}

pub fn parse_scores(text: &str) -> Vec<ScoreEntry> {
    text.lines()
        .filter_map(|line| {
            let (name, score) = line.split_once(',')?;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some(ScoreEntry {
                name: name.to_string(),
                score: score.trim().parse().ok()?,
            })
        })
        .collect()
}

pub fn save_scores(path: &Path, entries: &[ScoreEntry]) -> std::io::Result<()> {
    let mut text = String::new();
    for e in entries {
        text.push_str(&e.name);
        text.push(',');
        text.push_str(&e.score.to_string());
        text.push('\n');
    }
    fs::write(path, text)
}

/// Record a run: keep the highest score per name, sort descending, cap the list.
pub fn record_score(entries: &mut Vec<ScoreEntry>, name: &str, score: i32) {
    let name = sanitize_name(name);
    if name.is_empty() {
        return;
    }
    if let Some(e) = entries.iter_mut().find(|e| e.name == name) {
        if score > e.score {
            e.score = score;
        }
    } else {
        entries.push(ScoreEntry { name, score });
    }
    entries.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    entries.truncate(MAX_ENTRIES);
}

/// Names are CSV-safe UTF-8 tokens: Unicode letters/digits, space, `-`, `_`.
/// (`,`, newlines and other CSV metacharacters are still stripped, so the
/// file format stays one `name,score` row per line.)
pub fn sanitize_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_NAME_LEN)
        .collect()
}

pub fn load_last_name(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|s| sanitize_name(&s))
        .unwrap_or_default()
}

pub fn save_last_name(path: &Path, name: &str) -> std::io::Result<()> {
    fs::write(path, sanitize_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_roundtrip() {
        let text = "JARDA,1500\nPETA,900\nbad line\n,5\nNOVA,notanumber\n";
        let entries = parse_scores(text);
        assert_eq!(
            entries,
            vec![
                ScoreEntry {
                    name: "JARDA".into(),
                    score: 1500
                },
                ScoreEntry {
                    name: "PETA".into(),
                    score: 900
                },
            ]
        );
    }

    #[test]
    fn record_keeps_highest_per_name_sorted_and_capped() {
        let mut entries = Vec::new();
        record_score(&mut entries, "JARDA", 100);
        record_score(&mut entries, "PETA", 500);
        record_score(&mut entries, "JARDA", 50); // lower — ignored
        record_score(&mut entries, "JARDA", 300); // higher — updated
        assert_eq!(entries[0].name, "PETA");
        assert_eq!(entries[1].score, 300);
        for i in 0..12 {
            record_score(&mut entries, &format!("P{i:02}"), i * 10);
        }
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert!(entries.windows(2).all(|w| w[0].score >= w[1].score));
    }

    #[test]
    fn sanitize_strips_unsafe_and_truncates() {
        assert_eq!(sanitize_name("  Ja,da\"x "), "Jadax");
        assert_eq!(sanitize_name("verylongname123"), "verylongname");
        assert_eq!(sanitize_name(""), "");
    }

    #[test]
    fn sanitize_keeps_czech_diacritics_but_stays_csv_safe() {
        assert_eq!(sanitize_name("Janča"), "Janča");
        assert_eq!(sanitize_name("Pepa Řepa"), "Pepa Řepa");
        assert_eq!(sanitize_name("ŽĎÁba,1\nEVIL"), "ŽĎÁba1EVIL");
        // Truncation is per character, not per byte (č is 2 bytes in UTF-8).
        assert_eq!(sanitize_name("ččččččččččččč"), "čččččččččččč");
    }

    #[test]
    fn save_and_load_via_temp_file() {
        let dir = std::env::temp_dir().join(format!("rustman-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(SCORES_FILE);
        let mut entries = Vec::new();
        record_score(&mut entries, "TEST", 42);
        save_scores(&path, &entries).unwrap();
        assert_eq!(load_scores(&path), entries);
        let last = dir.join(LAST_NAME_FILE);
        save_last_name(&last, "TEST").unwrap();
        assert_eq!(load_last_name(&last), "TEST");
        fs::remove_dir_all(&dir).unwrap();
    }
}
