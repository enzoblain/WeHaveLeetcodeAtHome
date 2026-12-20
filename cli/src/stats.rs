//! `whlah stats`: progress over all problems, and the attempt history of one problem.
//!
//! Both read `<home>/history/<n>/runs.jsonl`, written by `whlah test` (see `saves`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::home;
use crate::index::{self, Entry};
use crate::language::{self, LANGUAGES};
use crate::saves::civil;

/// One line of `runs.jsonl`. Fields a run did not produce are `None`.
#[derive(Debug, PartialEq)]
pub struct Attempt {
    /// Unix time in seconds.
    pub at: i64,
    pub verdict: String,
    /// Short name of the language (`odin`); runs recorded before it was written have none.
    pub language: Option<String>,
    /// Slowest test, in milliseconds (accepted runs only).
    pub max_ms: Option<f64>,
    /// Peak memory, in megabytes (accepted runs on a backend that measures it).
    pub peak_mb: Option<f64>,
    pub limit_ms: Option<u64>,
    pub limit_mb: Option<u64>,
}

impl Attempt {
    fn accepted(&self) -> bool {
        self.verdict == "accepted"
    }
}

/// Parses the lines of a `runs.jsonl`; a line that is not an attempt is skipped.
pub fn parse_runs(text: &str) -> Vec<Attempt> {
    text.lines()
        .filter_map(|line| {
            let v: Value = serde_json::from_str(line).ok()?;
            Some(Attempt {
                at: v["at"].as_i64()?,
                verdict: v["verdict"].as_str()?.to_string(),
                language: v["language"].as_str().map(str::to_string),
                max_ms: v["maxMs"].as_f64(),
                peak_mb: v["peakMb"].as_f64(),
                limit_ms: v["limitMs"].as_u64(),
                limit_mb: v["limitMb"].as_u64(),
            })
        })
        .collect()
}

/// Attempts of problem `n`, oldest first (empty when it was never tested).
fn load_attempts(home: &Path, n: u32) -> Vec<Attempt> {
    let log = home.join("history").join(n.to_string()).join("runs.jsonl");
    let mut attempts = fs::read_to_string(log).map_or_else(|_| Vec::new(), |t| parse_runs(&t));
    attempts.sort_by_key(|a| a.at);
    attempts
}

/// Days in a row, ending today or yesterday, with at least one attempt. `days` are Unix day
/// numbers; a streak whose last day is older than yesterday is over.
fn streak(days: &BTreeSet<i64>, today: i64) -> usize {
    let mut day = match days.iter().next_back() {
        Some(&last) if last >= today - 1 => last,
        _ => return 0,
    };
    let mut count = 0;
    while days.contains(&day) {
        count += 1;
        day -= 1;
    }
    count
}

/// `solved / total` per label, labels in `order` first and the others alphabetically.
fn table(rows: &BTreeMap<String, (usize, usize)>, order: &[&str]) -> String {
    let mut keys: Vec<&String> = rows.keys().collect();
    keys.sort_by_key(|k| {
        (
            order.iter().position(|o| o == k).unwrap_or(order.len()),
            (*k).clone(),
        )
    });
    let width = keys.iter().map(|k| k.len()).max().unwrap_or(0);
    keys.iter()
        .map(|k| {
            let (solved, total) = rows[*k];
            format!("  {k:<width$}  {solved} / {total}\n")
        })
        .collect()
}

/// Problems solved per language, in the order of [`LANGUAGES`], then unknown ids.
fn language_table(solved: &BTreeMap<String, usize>) -> String {
    let mut rows: Vec<(usize, String, usize)> = solved
        .iter()
        .map(|(id, count)| {
            let position = LANGUAGES
                .iter()
                .position(|l| l.id == id)
                .unwrap_or(LANGUAGES.len());
            let name = language::by_id(id).map_or(id.clone(), |l| l.name.to_string());
            (position, name, *count)
        })
        .collect();
    rows.sort();
    let width = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(_, name, count)| format!("  {name:<width$}  {count} solved\n"))
        .collect()
}

/// The text of `whlah stats`; `now` is a Unix time in seconds.
pub fn overview(home: &Path, entries: &[Entry], now: i64) -> String {
    let mut by_difficulty: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut by_category: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut unsolved = Vec::new();
    let mut days = BTreeSet::new();
    let mut solved = 0;
    let mut by_language: BTreeMap<String, usize> = BTreeMap::new();
    for e in entries {
        let attempts = load_attempts(home, e.id);
        let done = attempts.iter().any(Attempt::accepted);
        let languages: BTreeSet<&str> = attempts
            .iter()
            .filter(|a| a.accepted())
            .filter_map(|a| a.language.as_deref())
            .collect();
        for id in languages {
            *by_language.entry(id.to_string()).or_default() += 1;
        }
        solved += usize::from(done);
        if !attempts.is_empty() && !done {
            unsolved.push((e, attempts.len()));
        }
        days.extend(attempts.iter().map(|a| a.at.div_euclid(86_400)));
        let counts = by_difficulty.entry(e.difficulty.clone()).or_default();
        counts.1 += 1;
        counts.0 += usize::from(done);
        for category in &e.categories {
            let counts = by_category.entry(category.clone()).or_default();
            counts.1 += 1;
            counts.0 += usize::from(done);
        }
    }
    let mut out = format!("Solved: {solved} / {}\n\nBy difficulty\n", entries.len());
    out += &table(&by_difficulty, &["easy", "medium", "hard"]);
    out += "\nBy category\n";
    out += &table(&by_category, &[]);
    if !by_language.is_empty() {
        out += "\nBy language\n";
        out += &language_table(&by_language);
    }
    out += &format!("\nAttempted, not solved: {}\n", unsolved.len());
    for (e, count) in unsolved {
        let plural = if count == 1 { "" } else { "s" };
        out += &format!("  {} {} ({count} attempt{plural})\n", e.id, e.title);
    }
    let streak = streak(&days, now.div_euclid(86_400));
    let plural = if streak == 1 { "" } else { "s" };
    out + &format!("\nDay streak: {streak} day{plural} (UTC)\n")
}

/// `value (percent of limit)`, or `-` when either is unknown.
fn with_percent(value: Option<f64>, limit: Option<u64>, unit: &str) -> String {
    match (value, limit) {
        (Some(v), Some(l)) if l > 0 => format!("{v:.1} {unit} ({:.0}%)", v / l as f64 * 100.0),
        (Some(v), _) => format!("{v:.1} {unit}"),
        _ => "-".to_string(),
    }
}

/// The text of `whlah history <n>`: every attempt, oldest first.
pub fn history(home: &Path, entry: &Entry) -> String {
    let attempts = load_attempts(home, entry.id);
    let mut out = format!("{} {} ({})\n", entry.id, entry.title, entry.difficulty);
    if attempts.is_empty() {
        return out + "No attempt yet: run `whlah test` on it.\n";
    }
    let limits = attempts
        .iter()
        .rev()
        .find_map(|a| a.limit_ms.zip(a.limit_mb));
    if let Some((ms, mb)) = limits {
        out += &format!("Limits: {ms} ms per test, {mb} MB\n");
    }
    out += "Time and memory are those of the worst test.\n\n";
    let rows: Vec<[String; 4]> = attempts
        .iter()
        .map(|a| {
            let (y, mo, d, h, mi, _) = civil(a.at);
            [
                format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"),
                a.verdict.clone(),
                with_percent(a.max_ms, a.limit_ms, "ms"),
                with_percent(a.peak_mb, a.limit_mb, "MB"),
            ]
        })
        .collect();
    let header = ["When (UTC)", "Verdict", "Time", "Memory"].map(String::from);
    let width: Vec<usize> = (0..4)
        .map(|c| {
            rows.iter()
                .chain([&header])
                .map(|r| r[c].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    for row in std::iter::once(&header).chain(&rows) {
        let cells: Vec<String> = row
            .iter()
            .zip(&width)
            .map(|(cell, w)| format!("{cell:<w$}"))
            .collect();
        out += &format!("{}\n", cells.join("  ").trim_end());
    }
    out
}

/// `whlah stats` (`n` is `None`) and `whlah history <n>`.
pub fn run(n: Option<u32>) -> Result<(), String> {
    let home = home::home()?;
    let index = index::load(&home.join("data"))?;
    match n {
        None => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| format!("clock before 1970: {e}"))?;
            print!("{}", overview(&home, &index.problems, now.as_secs() as i64));
        }
        Some(n) => {
            let entry = index
                .problems
                .iter()
                .find(|e| e.id == n)
                .ok_or_else(|| format!("no problem {n} in the catalogue"))?;
            print!("{}", history(&home, entry));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u32, difficulty: &str, categories: &[&str]) -> Entry {
        Entry {
            id,
            slug: format!("p{id}"),
            title: format!("Problem {id}"),
            difficulty: difficulty.into(),
            tags: vec![],
            categories: categories.iter().map(|c| c.to_string()).collect(),
            folder: format!("{id:04}-p{id}"),
        }
    }

    /// 2026-12-20 12:00 UTC.
    const NOW: i64 = 1_797_768_000;
    const DAY: i64 = 86_400;

    fn fixture(name: &str, runs: &[(u32, &str)]) -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("whlah-stats-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        for (n, lines) in runs {
            let dir = home.join("history").join(n.to_string());
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("runs.jsonl"), lines).unwrap();
        }
        home
    }

    fn line(at: i64, verdict: &str, extra: &str) -> String {
        format!(
            "{{\"at\":{at},\"verdict\":\"{verdict}\",\"limitMs\":1000,\"limitMb\":256{extra}}}\n"
        )
    }

    fn entries() -> Vec<Entry> {
        vec![
            entry(1, "easy", &["hashing"]),
            entry(2, "medium", &["linked-list", "math"]),
            entry(3, "hard", &["hashing"]),
            entry(4, "easy", &["math"]),
        ]
    }

    #[test]
    fn the_overview_counts_by_difficulty_and_category() {
        let one = line(NOW - DAY, "wrong-answer", "") + &line(NOW, "accepted", ",\"maxMs\":2.0");
        let two = line(NOW, "accepted", ",\"maxMs\":1.0");
        let three = line(NOW - 2 * DAY, "time-limit", "");
        let home = fixture("overview", &[(1, &one), (2, &two), (3, &three)]);
        let text = overview(&home, &entries(), NOW);
        fs::remove_dir_all(&home).unwrap();
        let expected = "\
Solved: 2 / 4

By difficulty
  easy    1 / 2
  medium  1 / 1
  hard    0 / 1

By category
  hashing      1 / 2
  linked-list  1 / 1
  math         1 / 2

Attempted, not solved: 1
  3 Problem 3 (1 attempt)

Day streak: 3 days (UTC)
";
        assert_eq!(text, expected);
    }

    #[test]
    fn the_overview_counts_solved_problems_per_language() {
        let lang = |at, verdict, id: &str| line(at, verdict, &format!(",\"language\":\"{id}\""));
        let one = lang(NOW, "accepted", "odin") + &lang(NOW, "accepted", "rust");
        let two = lang(NOW, "accepted", "odin") + &lang(NOW, "accepted", "odin");
        let three = lang(NOW, "wrong-answer", "python");
        let home = fixture("languages", &[(1, &one), (2, &two), (3, &three)]);
        let text = overview(&home, &entries(), NOW);
        fs::remove_dir_all(&home).unwrap();
        assert!(
            text.contains("\nBy language\n  Odin  2 solved\n  Rust  1 solved\n\n"),
            "{text}"
        );
        assert!(!text.contains("Python"));
    }

    #[test]
    fn a_problem_never_tested_counts_only_in_the_totals() {
        let home = fixture("empty", &[]);
        let text = overview(&home, &entries(), NOW);
        assert!(text.starts_with("Solved: 0 / 4"));
        assert!(text.contains("Attempted, not solved: 0"));
        assert!(text.contains("Day streak: 0 days"));
    }

    #[test]
    fn the_streak_survives_until_the_end_of_tomorrow_but_not_longer() {
        let days: BTreeSet<i64> = [10, 11, 13, 14].into();
        assert_eq!(streak(&days, 14), 2);
        assert_eq!(streak(&days, 15), 2);
        assert_eq!(streak(&days, 16), 0);
        assert_eq!(streak(&BTreeSet::new(), 16), 0);
    }

    #[test]
    fn the_history_shows_each_attempt_with_its_percent_of_the_limits() {
        let runs = line(NOW - 60, "wrong-answer", "")
            + &line(NOW, "accepted", ",\"maxMs\":250.0,\"peakMb\":64.0");
        let home = fixture("history", &[(1, &runs)]);
        let text = history(&home, &entries()[0]);
        fs::remove_dir_all(&home).unwrap();
        let expected = "\
1 Problem 1 (easy)
Limits: 1000 ms per test, 256 MB
Time and memory are those of the worst test.

When (UTC)        Verdict       Time            Memory
2026-12-20 11:59  wrong-answer  -               -
2026-12-20 12:00  accepted      250.0 ms (25%)  64.0 MB (25%)
";
        assert_eq!(text, expected);
    }

    #[test]
    fn a_problem_without_attempt_says_so() {
        let home = fixture("none", &[]);
        assert!(history(&home, &entries()[0]).contains("No attempt yet"));
    }

    #[test]
    fn lines_that_are_not_attempts_are_skipped() {
        let text = format!("garbage\n{{\"at\":1}}\n{}", line(5, "accepted", ""));
        assert_eq!(parse_runs(&text).len(), 1);
    }
}
