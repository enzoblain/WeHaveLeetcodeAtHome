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
