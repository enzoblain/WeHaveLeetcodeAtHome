//! Loading `index.json`, the catalogue written by the pipeline.

use std::fs;
use std::path::Path;

use serde::Deserialize;

/// The format version of `index.json` this CLI understands.
pub const FORMAT_VERSION: u32 = 1;

/// One problem of the catalogue.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub slug: String,
    pub title: String,
    pub difficulty: String,
    pub tags: Vec<String>,
    pub categories: Vec<String>,
    pub folder: String,
}

/// The catalogue of built problems.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub format_version: u32,
    pub problems: Vec<Entry>,
}

/// A problem named on the command line: its number or its slug.
#[derive(Clone, Debug, PartialEq)]
pub enum ProblemRef {
    Number(u32),
    Slug(String),
}

impl std::str::FromStr for ProblemRef {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if let Ok(n) = text.parse::<u32>() {
            return Ok(Self::Number(n));
        }
        let slug = text.to_lowercase();
        let valid = !slug.is_empty()
            && slug
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if valid {
            Ok(Self::Slug(slug))
        } else {
            Err(format!("`{text}` is neither a problem number nor a slug"))
        }
    }
}

impl Index {
    /// The entry a number or slug names; an unknown slug suggests the closest ones.
    pub fn find(&self, wanted: &ProblemRef) -> Result<&Entry, String> {
        match wanted {
            ProblemRef::Number(n) => self
                .problems
                .iter()
                .find(|e| e.id == *n)
                .ok_or_else(|| format!("no problem {n} in the catalogue")),
            ProblemRef::Slug(slug) => self
                .problems
                .iter()
                .find(|e| e.slug == *slug)
                .ok_or_else(|| self.unknown_slug(slug)),
        }
    }

    fn unknown_slug(&self, slug: &str) -> String {
        let limit = (slug.chars().count() / 3).max(2);
        let mut near: Vec<(usize, &str)> = self
            .problems
            .iter()
            .map(|e| (crate::search::distance(slug, &e.slug), e.slug.as_str()))
            .filter(|(d, _)| *d <= limit)
            .collect();
        near.sort();
        near.truncate(3);
        if near.is_empty() {
            return format!("no problem `{slug}` in the catalogue");
        }
        let names: Vec<String> = near.iter().map(|(_, s)| format!("`{s}`")).collect();
        format!(
            "no problem `{slug}` in the catalogue; did you mean {}?",
            names.join(", ")
        )
    }
}

/// The number of a problem named by number or slug, read from the catalogue.
pub fn resolve(wanted: &ProblemRef) -> Result<u32, String> {
    let index = load(&crate::home::data_dir()?)?;
    index.find(wanted).map(|e| e.id)
}

/// Reads `index.json` from the data folder.
pub fn load(data_dir: &Path) -> Result<Index, String> {
    let path = data_dir.join("index.json");
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "cannot read {}: {e}; run `whlah fetch` first",
            path.display()
        )
    })?;
    parse(&text).map_err(|e| format!("invalid {}: {e}", path.display()))
}

fn parse(text: &str) -> Result<Index, String> {
    let index: Index = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if index.format_version != FORMAT_VERSION {
        return Err(format!(
            "format version {} is not supported (expected {FORMAT_VERSION}); run `whlah fetch`",
            index.format_version
        ));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"formatVersion":1,"problems":[{"id":1,"slug":"two-sum",
        "title":"Two Sum","difficulty":"easy","tags":["array","hash-table"],
        "categories":["hashing"],"folder":"0001-two-sum"}]}"#;

    #[test]
    fn parses_an_index() {
        let index = parse(SAMPLE).unwrap();
        assert_eq!(index.problems.len(), 1);
        assert_eq!(index.problems[0].folder, "0001-two-sum");
        assert_eq!(index.problems[0].tags, ["array", "hash-table"]);
    }

    #[test]
    fn rejects_an_unknown_format_version() {
        let err = parse(&SAMPLE.replace("\"formatVersion\":1", "\"formatVersion\":9")).unwrap_err();
        assert!(err.contains("not supported"));
    }

    #[test]
    fn a_number_and_a_slug_name_the_same_problem() {
        let index = parse(SAMPLE).unwrap();
        let by_number = index.find(&"1".parse().unwrap()).unwrap();
        let by_slug = index.find(&"two-sum".parse().unwrap()).unwrap();
        assert_eq!(by_number, by_slug);
    }

    #[test]
    fn an_unknown_slug_suggests_the_closest() {
        let index = parse(SAMPLE).unwrap();
        let err = index.find(&"two-sm".parse().unwrap()).unwrap_err();
        assert!(err.contains("did you mean `two-sum`"), "{err}");
        let err = index.find(&"zzzzzzzz".parse().unwrap()).unwrap_err();
        assert!(!err.contains("did you mean"));
    }

    #[test]
    fn rejects_a_reference_that_is_neither() {
        assert!("two sum!".parse::<ProblemRef>().is_err());
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(parse("{").is_err());
    }

    #[test]
    fn loads_from_a_data_folder() {
        let dir = std::env::temp_dir().join(format!("whlah-index-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("index.json"), SAMPLE).unwrap();
        let index = load(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(index.problems[0].id, 1);
    }

    #[test]
    fn missing_index_suggests_fetch() {
        let err = load(Path::new("/nonexistent/whlah")).unwrap_err();
        assert!(err.contains("whlah fetch"));
    }
}
