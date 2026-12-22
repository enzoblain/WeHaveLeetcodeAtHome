//! `whlah list` and `whlah random`: filtering the catalogue.

use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::checkers;
use crate::home;
use crate::index::{self, Entry};
use crate::problem::{self, Comparison};

/// The filters shared by `list` and `random`; an empty filter matches everything.
#[derive(Debug, Default)]
pub struct Filters {
    pub tag: Option<String>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub text: Option<String>,
    /// Also keep the problems that cannot be judged yet (their checker is not built in).
    pub all: bool,
}

/// Lowercases and turns spaces and underscores into dashes, so `Hash Table` equals `hash-table`.
fn normalize(value: &str) -> String {
    value.trim().to_lowercase().replace([' ', '_'], "-")
}

/// Expands the short names people type (`dp`) to the catalogue's name.
fn alias(value: &str) -> String {
    let value = normalize(value);
    match value.as_str() {
        "dp" => "dynamic-programming".to_string(),
        _ => value,
    }
}

fn has(values: &[String], wanted: &str) -> bool {
    let wanted = alias(wanted);
    values.iter().any(|v| normalize(v) == wanted)
}

impl Filters {
    /// Whether a problem passes every filter given.
    pub fn matches(&self, entry: &Entry) -> bool {
        self.tag.as_deref().is_none_or(|t| has(&entry.tags, t))
            && self
                .category
                .as_deref()
                .is_none_or(|c| has(&entry.categories, c))
            && self
                .difficulty
                .as_deref()
                .is_none_or(|d| normalize(d) == normalize(&entry.difficulty))
            && self.text.as_deref().is_none_or(|t| {
                // Every word must match, wherever it sits: `sum two` finds Two Sum.
                t.split_whitespace().all(|word| {
                    let word = word.to_lowercase();
                    entry.title.to_lowercase().contains(&word)
                        || entry.slug.to_lowercase().contains(&normalize(&word))
                        || entry.id.to_string() == word
                })
            })
    }
}

/// The problems passing the filters, in catalogue order.
pub fn filter<'a>(problems: &'a [Entry], filters: &Filters) -> Vec<&'a Entry> {
    problems.iter().filter(|e| filters.matches(e)).collect()
}

/// Whether the problem needs a checker that is not built in, so `test` cannot judge it.
///
/// A problem whose `problem.json` cannot be read stays visible: `test` reports that error.
fn not_judged(data: &Path, entry: &Entry) -> bool {
    problem::load(&data.join("problems").join(&entry.folder))
        .is_ok_and(|p| {
            matches!(&p.comparison, Comparison::Checker { checker } if !checkers::is_built_in(checker))
        })
}

/// The problems to list: those passing the filters, without the unjudgeable ones unless `all`.
fn visible<'a>(data: &Path, problems: &'a [Entry], filters: &Filters) -> Vec<&'a Entry> {
    let mut found = filter(problems, filters);
    if !filters.all {
        found.retain(|e| !not_judged(data, e));
    }
    found
}

fn line(entry: &Entry) -> String {
    format!(
        "{:>4}  {:<6}  {}  [{}]",
        entry.id,
        entry.difficulty,
        entry.title,
        entry.tags.join(", ")
    )
}

/// Edit distance between two short strings.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The valid value closest to `wanted`, when it is close enough to be a likely typo. A
/// misspelt start of a long value counts too (`dynamc` for `dynamic-programming`), one
/// edit dearer than the whole value.
pub fn closest<'a>(wanted: &str, valid: &[&'a str]) -> Option<&'a str> {
    let wanted = normalize(wanted);
    let cost = |v: &str| {
        let start: String = v.chars().take(wanted.chars().count()).collect();
        distance(&wanted, v).min(distance(&wanted, &start) + 1)
    };
    let best = valid.iter().min_by_key(|v| cost(v))?;
    (cost(best) <= (wanted.chars().count() / 3).max(2)).then_some(*best)
}

/// Refuses a category or a tag the catalogue does not have, suggesting the closest one.
fn check_known(
    kind: &str,
    wanted: Option<&str>,
    valid: Vec<&str>,
    list_all: bool,
) -> Result<(), String> {
    let Some(wanted) = wanted else {
        return Ok(());
    };
    let mut valid = valid;
    valid.sort_unstable();
    valid.dedup();
    let wanted_name = alias(wanted);
    if valid.iter().any(|v| normalize(v) == wanted_name) {
        return Ok(());
    }
    let hint = closest(&wanted_name, &valid)
        .map(|c| format!("; did you mean `{c}`?"))
        .unwrap_or_default();
    let all = if list_all {
        format!("\nvalid categories: {}", valid.join(", "))
    } else {
        String::new()
    };
    Err(format!("unknown {kind} `{wanted}`{hint}{all}"))
}

/// Refuses a category or a tag the catalogue does not have.
fn check_filters(problems: &[Entry], filters: &Filters) -> Result<(), String> {
    check_known(
        "category",
        filters.category.as_deref(),
        problems
            .iter()
            .flat_map(|e| e.categories.iter().map(String::as_str))
            .collect(),
        true,
    )?;
    check_known(
        "tag",
        filters.tag.as_deref(),
        problems
            .iter()
            .flat_map(|e| e.tags.iter().map(String::as_str))
            .collect(),
        false,
    )
}

/// Writes the lines to stdout; a closed pipe (`whlah list | head`) ends quietly instead of panicking.
fn print_lines(lines: impl Iterator<Item = String>) -> Result<(), String> {
    write_lines(&mut io::stdout().lock(), lines)
}

fn write_lines(out: &mut impl Write, lines: impl Iterator<Item = String>) -> Result<(), String> {
    for text in lines {
        match writeln!(out, "{text}") {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            Err(e) => return Err(format!("cannot write to the output: {e}")),
        }
    }
    match out.flush() {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            Err(format!("cannot write to the output: {e}"))
        }
        _ => Ok(()),
    }
}

/// The problems matching the filters, or an error naming a wrong category or an empty result.
fn matching(filters: &Filters) -> Result<(Vec<Entry>, usize), String> {
    let data = home::data_dir()?;
    let index = index::load(&data)?;
    check_filters(&index.problems, filters)?;
    let found = visible(&data, &index.problems, filters);
    if found.is_empty() {
        return Err("no problem matches these filters".to_string());
    }
    let total = found.len();
    let ids: Vec<u32> = found.iter().map(|e| e.id).collect();
    let owned = index
        .problems
        .into_iter()
        .filter(|e| ids.contains(&e.id))
        .collect();
    Ok((owned, total))
}

/// The JSON of a catalogue entry, as `list` and `random` print it with `--json`.
pub fn entry_json(entry: &Entry) -> Value {
    json!({
        "id": entry.id,
        "slug": entry.slug,
        "title": entry.title,
        "difficulty": entry.difficulty,
        "tags": entry.tags,
        "categories": entry.categories,
    })
}

/// Prints the matching problems, one per line, at most `limit`, then a count on stderr.
///
/// With `json`, prints one object instead (`total` matches, the `problems` shown).
pub fn list(filters: &Filters, limit: Option<usize>, json: bool) -> Result<(), String> {
    let (found, total) = matching(filters)?;
    let shown = limit.map_or(total, |l| l.min(total));
    if json {
        let problems: Vec<Value> = found.iter().take(shown).map(entry_json).collect();
        return print_lines(std::iter::once(
            json!({ "total": total, "problems": problems }).to_string(),
        ));
    }
    print_lines(found.iter().take(shown).map(line))?;
    crate::output::warn(&count_line(shown, total));
    Ok(())
}

/// The line that ends a listing, on stderr.
fn count_line(shown: usize, total: usize) -> String {
    if shown < total {
        format!("{shown} of {total} {}", problems(total))
    } else {
        format!("{total} {}", problems(total))
    }
}

fn problems(count: usize) -> &'static str {
    if count == 1 {
        "problem"
    } else {
        "problems"
    }
}

/// Picks an index below `len` from a seed; `len` must be positive.
fn pick(seed: u64, len: usize) -> usize {
    // splitmix64 finalizer, so that close clock values do not pick close problems.
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % len as u64) as usize
}

/// Picks one random problem among those passing the filters and prints it; returns its number.
///
/// With `json`, prints the problem as one object instead of a line.
pub fn random(filters: &Filters, json: bool) -> Result<u32, String> {
    let (found, total) = matching(filters)?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let entry = &found[pick(seed, total)];
    let text = if json {
        entry_json(entry).to_string()
    } else {
        line(entry)
    };
    print_lines(std::iter::once(text))?;
    Ok(entry.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn entry(id: u32, title: &str, difficulty: &str, tags: &[&str], cats: &[&str]) -> Entry {
        Entry {
            id,
            slug: title.to_lowercase().replace(' ', "-"),
            title: title.to_string(),
            difficulty: difficulty.to_string(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            categories: cats.iter().map(|s| s.to_string()).collect(),
            folder: format!("{id:04}"),
        }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry(1, "Two Sum", "easy", &["array", "hash-table"], &["hashing"]),
            entry(
                70,
                "Climbing Stairs",
                "easy",
                &["dynamic-programming"],
                &["dynamic-programming"],
            ),
            entry(
                322,
                "Coin Change",
                "medium",
                &["dynamic-programming", "array"],
                &["dynamic-programming"],
            ),
            entry(
                42,
                "Trapping Rain Water",
                "hard",
                &["array", "two-pointers"],
                &["arrays"],
            ),
        ]
    }

    fn ids(filters: &Filters) -> Vec<u32> {
        let problems = sample();
        filter(&problems, filters).iter().map(|e| e.id).collect()
    }

    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    #[test]
    fn no_filter_matches_everything() {
        assert_eq!(ids(&Filters::default()), [1, 70, 322, 42]);
    }

    #[test]
    fn filters_by_tag_with_the_dp_alias() {
        let f = Filters {
            tag: some("dp"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [70, 322]);
    }

    #[test]
    fn tag_matching_ignores_case_and_spaces() {
        let f = Filters {
            tag: some("Hash Table"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [1]);
    }

    #[test]
    fn every_word_of_the_text_matches_in_any_order() {
        let f = |t: &str| Filters {
            text: some(t),
            ..Default::default()
        };
        assert_eq!(ids(&f("sum two")), [1]);
        assert_eq!(ids(&f("rain  trapping")), [42]);
        assert!(ids(&f("two water")).is_empty());
    }

    #[test]
    fn an_unknown_tag_suggests_the_closest() {
        let f = Filters {
            tag: some("hash-tabel"),
            ..Default::default()
        };
        let err = check_filters(&sample(), &f).unwrap_err();
        assert!(err.contains("unknown tag `hash-tabel`"), "{err}");
        assert!(err.contains("did you mean `hash-table`?"), "{err}");
    }

    #[test]
    fn filters_by_category() {
        let f = Filters {
            category: some("hashing"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [1]);
    }

    #[test]
    fn filters_by_difficulty() {
        let f = Filters {
            difficulty: some("Hard"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [42]);
    }

    #[test]
    fn filters_combine_with_and() {
        let f = Filters {
            tag: some("dp"),
            difficulty: some("medium"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [322]);
    }

    #[test]
    fn text_matches_title_slug_or_id() {
        let by_title = Filters {
            text: some("coin"),
            ..Default::default()
        };
        assert_eq!(ids(&by_title), [322]);
        let by_slug = Filters {
            text: some("rain-water"),
            ..Default::default()
        };
        assert_eq!(ids(&by_slug), [42]);
        let by_id = Filters {
            text: some("70"),
            ..Default::default()
        };
        assert_eq!(ids(&by_id), [70]);
    }

    #[test]
    fn unmatched_filters_give_nothing() {
        let f = Filters {
            tag: some("graph"),
            ..Default::default()
        };
        assert!(ids(&f).is_empty());
    }

    #[test]
    fn slug_style_text_matches_a_title_with_spaces() {
        let f = Filters {
            text: some("two sum"),
            ..Default::default()
        };
        assert_eq!(ids(&f), [1]);
    }

    #[test]
    fn closest_suggests_a_near_value_only() {
        let valid = ["graph", "hashing", "dynamic-programming"];
        assert_eq!(closest("hasing", &valid), Some("hashing"));
        assert_eq!(
            closest("Dynamic Programing", &valid),
            Some("dynamic-programming")
        );
        assert_eq!(closest("dynamc", &valid), Some("dynamic-programming"));
        assert_eq!(closest("zzzzzzzz", &valid), None);
    }

    #[test]
    fn unknown_category_is_refused_with_a_suggestion() {
        let problems = sample();
        let f = Filters {
            category: some("hashin"),
            ..Default::default()
        };
        let err = check_filters(&problems, &f).unwrap_err();
        assert!(err.contains("did you mean `hashing`"), "{err}");
        assert!(err.contains("valid categories: arrays, dynamic-programming, hashing"));
        let ok = Filters {
            category: some("Dynamic Programming"),
            ..Default::default()
        };
        assert!(check_filters(&problems, &ok).is_ok());
    }

    #[test]
    fn category_check_accepts_the_dp_alias() {
        let f = Filters {
            category: some("dp"),
            ..Default::default()
        };
        assert!(check_filters(&sample(), &f).is_ok());
    }

    #[test]
    fn count_line_tells_when_the_limit_cut_the_list() {
        assert_eq!(count_line(5, 270), "5 of 270 problems");
        assert_eq!(count_line(6, 6), "6 problems");
        assert_eq!(count_line(1, 1), "1 problem");
    }

    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn a_closed_pipe_ends_quietly() {
        let lines = ["a", "b"].map(String::from);
        assert!(write_lines(&mut ClosedPipe, lines.into_iter()).is_ok());
    }

    #[test]
    fn pick_stays_in_range_and_varies() {
        let picks: Vec<usize> = (0..50).map(|s| pick(s, 7)).collect();
        assert!(picks.iter().all(|&p| p < 7));
        assert!(picks.iter().any(|&p| p != picks[0]));
    }

    #[test]
    fn checker_problems_show_only_with_all() {
        let data = std::env::temp_dir().join(format!("whlah-search-{}", std::process::id()));
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/examples");
        let problems = data.join("problems");
        fs::create_dir_all(problems.join("0001")).unwrap();
        fs::create_dir_all(problems.join("0089")).unwrap();
        let json = fs::read_to_string(example.join("0001-two-sum/problem.json")).unwrap();
        fs::write(problems.join("0001/problem.json"), &json).unwrap();
        let checker = json.replace(
            r#"{ "mode": "unordered", "levels": 1 }"#,
            r#"{ "mode": "checker", "checker": "x" }"#,
        );
        fs::write(problems.join("0089/problem.json"), &checker).unwrap();
        // A problem whose checker is built in is judged, so it is always listed.
        fs::create_dir_all(problems.join("0210")).unwrap();
        let built_in = checker.replace(r#""checker": "x""#, r#""checker": "course-schedule-ii""#);
        fs::write(problems.join("0210/problem.json"), built_in).unwrap();
        let all = vec![
            entry(1, "Two Sum", "easy", &[], &[]),
            entry(89, "Gray Code", "medium", &[], &[]),
            entry(210, "Course Schedule II", "medium", &[], &[]),
        ];
        let shown = |all_flag| {
            let f = Filters {
                all: all_flag,
                ..Filters::default()
            };
            visible(&data, &all, &f)
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(false), [1, 210]);
        assert_eq!(shown(true), [1, 89, 210]);
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_json_of_an_entry_has_its_documented_fields() {
        let e = entry(1, "Two Sum", "easy", &["array"], &["hashing"]);
        let v = entry_json(&e);
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            ["categories", "difficulty", "id", "slug", "tags", "title"]
        );
        assert_eq!(v["id"], 1);
        assert_eq!(v["slug"], "two-sum");
        assert_eq!(v["tags"], json!(["array"]));
        assert_eq!(v["categories"], json!(["hashing"]));
    }
}
