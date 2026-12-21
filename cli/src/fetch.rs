//! `whlah fetch`: runs the data pipeline into `<home>/data`.

use std::env;
use std::path::PathBuf;
use std::process::Command;

use crate::home::{self, HOME_VAR};
use crate::index;
use crate::output;

/// Variable that points to the `pipeline/` folder when it is not where the CLI was built.
pub const PIPELINE_VAR: &str = "WHLAH_PIPELINE";

/// Folder of the pipeline project: `$WHLAH_PIPELINE`, else the `pipeline/` next to `cli/`
/// in the checkout this binary was built from.
pub fn pipeline_dir() -> PathBuf {
    env::var_os(PIPELINE_VAR)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pipeline"))
}

/// Arguments given to `uv` to build the data into `data_dir`.
pub fn uv_args(
    pipeline: &std::path::Path,
    data_dir: &std::path::Path,
    limit: Option<u32>,
) -> Vec<String> {
    let mut args = vec![
        "run".to_string(),
        "--project".to_string(),
        pipeline.display().to_string(),
        "pipeline".to_string(),
        "build".to_string(),
        "--out".to_string(),
        data_dir.display().to_string(),
    ];
    if let Some(limit) = limit {
        args.push("--limit".to_string());
        args.push(limit.to_string());
    }
    args
}

/// Builds the data and prints how many problems the catalogue holds.
pub fn run(limit: Option<u32>) -> Result<(), String> {
    let home = home::home()?;
    let data_dir = home::data_dir()?;
    let pipeline = pipeline_dir();
    if !pipeline.join("pyproject.toml").is_file() {
        return Err(format!(
            "pipeline not found at {}; set {PIPELINE_VAR} to the pipeline/ folder",
            pipeline.display()
        ));
    }
    home::mark(&home)?;
    let status = Command::new("uv")
        .args(uv_args(&pipeline, &data_dir, limit))
        .env(HOME_VAR, &home)
        .status()
        .map_err(|e| format!("cannot run uv (is it installed?): {e}"))?;
    if !status.success() {
        return Err(format!("the pipeline failed ({status})"));
    }
    let catalogue = index::load(&data_dir)?;
    output::print(&format!(
        "{} problems in {}\n",
        catalogue.problems.len(),
        data_dir.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn builds_into_the_data_folder() {
        let args = uv_args(Path::new("/p"), Path::new("/h/data"), None);
        assert_eq!(args[..3], ["run", "--project", "/p"]);
        assert!(args.windows(2).any(|w| w == ["--out", "/h/data"]));
        assert!(!args.contains(&"--limit".to_string()));
    }

    #[test]
    fn limit_is_forwarded() {
        let args = uv_args(Path::new("/p"), Path::new("/h/data"), Some(50));
        assert!(args.windows(2).any(|w| w == ["--limit", "50"]));
    }

    #[test]
    fn default_pipeline_is_next_to_cli() {
        if env::var_os(PIPELINE_VAR).is_none() {
            assert!(pipeline_dir().join("pyproject.toml").is_file());
        }
    }
}
