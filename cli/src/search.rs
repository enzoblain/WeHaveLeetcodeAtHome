//! `whlah search` and `whlah random`: filtering the catalogue.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::home;
use crate::index::{self, Entry};

/// The filters shared by `search` and `random`; an empty filter matches everything.
#[derive(Debug, Default)]
pub struct Filters {
    pub tag: Option<String>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub text: Option<String>,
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
                let t = t.trim().to_lowercase();
                entry.title.to_lowercase().contains(&t)
                    || entry.slug.to_lowercase().contains(&t)
                    || entry.id.to_string() == t
            })
    }
}

/// The problems passing the filters, in catalogue order.
pub fn filter<'a>(problems: &'a [Entry], filters: &Filters) -> Vec<&'a Entry> {
    problems.iter().filter(|e| filters.matches(e)).collect()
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

/// Prints the matching problems, one per line.
pub fn search(filters: &Filters) -> Result<(), String> {
    let index = index::load(&home::data_dir()?)?;
    let found = filter(&index.problems, filters);
    if found.is_empty() {
        return Err("no problem matches these filters".to_string());
    }
    for entry in &found {
        println!("{}", line(entry));
    }
    println!("{} problem(s)", found.len());
    Ok(())
}

/// Picks an index below `len` from a seed; `len` must be positive.
fn pick(seed: u64, len: usize) -> usize {
    // splitmix64 finalizer, so that close clock values do not pick close problems.
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % len as u64) as usize
}

/// Prints one random problem among those passing the filters.
pub fn random(filters: &Filters) -> Result<(), String> {
    let index = index::load(&home::data_dir()?)?;
    let found = filter(&index.problems, filters);
    if found.is_empty() {
        return Err("no problem matches these filters".to_string());
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    println!("{}", line(found[pick(seed, found.len())]));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn pick_stays_in_range_and_varies() {
        let picks: Vec<usize> = (0..50).map(|s| pick(s, 7)).collect();
        assert!(picks.iter().all(|&p| p < 7));
        assert!(picks.iter().any(|&p| p != picks[0]));
    }
}
