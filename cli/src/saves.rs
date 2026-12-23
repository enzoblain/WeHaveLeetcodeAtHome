//! Saved answers: the latest code of each problem and the history of every run.
//!
//! ```text
//! <home>/solutions/odin/<folder>.odin           latest code of each problem
//! <home>/history/<n>/<stamp>-<verdict>.odin     one dated copy per `whlah test`
//! <home>/history/<n>/<stamp>-closed.odin        one dated copy per `whlah close`
//! <home>/history/<n>/<stamp>-saved.odin         one dated copy per `whlah save`
//! <home>/history/<n>/runs.jsonl                 one JSON line per `whlah test`
//! ```
//!
//! Shown for Odin: each language saves to `solutions/<id>/` with its own extension, and its
//! history copies carry that extension, so the languages of one problem stay apart.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::language::Language;
use crate::problem::Limits;
use crate::runner::Verdict;

/// Path of the latest saved answer file `file` (`0001-two-sum.odin`) in `language`.
pub fn latest_path(home: &Path, language: &Language, file: &str) -> PathBuf {
    home.join("solutions").join(language.id).join(file)
}

/// Whether two paths are the same file: one canonical path, or a hard link to it.
fn same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(x), Ok(y)) = (a.canonicalize(), b.canonicalize()) {
        if x == y {
            return true;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (fs::metadata(a), fs::metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    false
}

/// Errors when `answer` is the saved file itself or a link to it: copying a file onto
/// itself would empty it, so such an answer is never worked on.
pub fn refuse_saved_file(
    home: &Path,
    language: &Language,
    file: &str,
    answer: &Path,
) -> Result<(), String> {
    let target = latest_path(home, language, file);
    if same_file(answer, &target) {
        return Err(format!(
            "{} is the saved answer itself (or a link to it): copy it to another folder first",
            answer.display()
        ));
    }
    Ok(())
}

/// Writes `bytes` to `target` through a temporary file in the same folder, then renames it
/// over `target`: a reader never sees half a file, and a read-only `target` is replaced.
/// The new file gets the default mode, never that of the answer.
fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target.parent().expect("saved path has a parent");
    let name = target.file_name().expect("saved path has a name");
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = parent.join(temp_name);
    let written = fs::write(&temp, bytes).and_then(|()| fs::rename(&temp, target));
    if let Err(e) = written {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot save {}: {e}", target.display()));
    }
    Ok(())
}

/// Saves `bytes`, the answer as it was read, as the latest-saved path, creating folders as
/// needed. Errors, saving nothing, when `answer` is the saved file itself.
pub fn save_latest(
    home: &Path,
    language: &Language,
    file: &str,
    answer: &Path,
    bytes: &[u8],
) -> Result<(), String> {
    refuse_saved_file(home, language, file, answer)?;
    let target = latest_path(home, language, file);
    let parent = target.parent().expect("saved path has a parent");
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    write_atomic(&target, bytes)
}

/// Writes `bytes` as a new dated copy `<stamp>-<tag>.<extension>` in `history/<n>/`; never
/// replaces an existing copy.
fn dated_copy(home: &Path, n: u32, extension: &str, tag: &str, bytes: &[u8]) -> Result<(), String> {
    let dir = home.join("history").join(n.to_string());
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("clock before 1970: {e}"))?
        .as_millis();
    let mut copy = dir.join(format!("{}-{tag}.{extension}", stamp(millis)));
    let mut extra = 1;
    while copy.exists() {
        copy = dir.join(format!("{}-{extra}-{tag}.{extension}", stamp(millis)));
        extra += 1;
    }
    write_atomic(&copy, bytes)
}

/// Saves the answer at `answer` as the latest version for `whlah save` and `whlah close`
/// (`tag` is `saved` or `closed` in the dated copy), keeping every
/// version: the previous save gets a dated copy when no history copy holds it yet, and the
/// new answer gets one too, so nothing is overwritten without a copy.
pub fn close_save(
    home: &Path,
    n: u32,
    language: &Language,
    file: &str,
    answer: &Path,
    tag: &str,
) -> Result<(), String> {
    refuse_saved_file(home, language, file, answer)?;
    let new = fs::read(answer).map_err(|e| format!("cannot read {}: {e}", answer.display()))?;
    keep_previous(home, n, language, file, &new)?;
    dated_copy(home, n, language.extension, tag, &new)?;
    save_latest(home, language, file, answer, &new)
}

/// Gives the latest saved answer a `previous` dated copy before `new` replaces it, unless it
/// equals `new` or a history copy already holds it.
fn keep_previous(
    home: &Path,
    n: u32,
    language: &Language,
    file: &str,
    new: &[u8],
) -> Result<(), String> {
    let extension = language.extension;
    if let Ok(old) = fs::read(latest_path(home, language, file)) {
        if old != new && !in_history(home, n, extension, &old) {
            dated_copy(home, n, extension, "previous", &old)?;
        }
    }
    Ok(())
}

/// Whether a dated copy with this extension in `history/<n>/` already holds exactly `bytes`.
fn in_history(home: &Path, n: u32, extension: &str, bytes: &[u8]) -> bool {
    let dir = home.join("history").join(n.to_string());
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            e.path().extension().is_some_and(|x| x == extension)
                && fs::read(e.path()).is_ok_and(|b| b == bytes)
        })
    })
}

/// Short name of a verdict, used in file names and `runs.jsonl`.
pub fn verdict_name(verdict: &Verdict) -> &'static str {
    match verdict {
        Verdict::Accepted { .. } => "accepted",
        Verdict::WrongAnswer { .. } => "wrong-answer",
        Verdict::TimeLimit { .. } => "time-limit",
        Verdict::MemoryLimit { .. } => "memory-limit",
        Verdict::RuntimeError { .. } => "runtime-error",
        Verdict::CompileError { .. } => "compile-error",
        Verdict::NotJudged { .. } => "not-judged",
    }
}

/// Records a finished `whlah test`: saves `bytes`, the answer as it was judged, as the latest
/// version, adds a dated copy to `history/<n>/` and appends one line, naming the language, to its `runs.jsonl`.
pub fn record(
    home: &Path,
    n: u32,
    language: &Language,
    file: &str,
    (answer, bytes): (&Path, &[u8]),
    verdict: &Verdict,
    limits: Limits,
) -> Result<(), String> {
    refuse_saved_file(home, language, file, answer)?;
    keep_previous(home, n, language, file, bytes)?;
    save_latest(home, language, file, answer, bytes)?;
    let extension = language.extension;
    let dir = home.join("history").join(n.to_string());
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("clock before 1970: {e}"))?;
    let name = verdict_name(verdict);
    let mut copy = dir.join(format!("{}-{name}.{extension}", stamp(now.as_millis())));
    // Two runs in the same millisecond must not share a copy.
    let mut extra = 1;
    while copy.exists() {
        copy = dir.join(format!(
            "{}-{extra}-{name}.{extension}",
            stamp(now.as_millis())
        ));
        extra += 1;
    }
    write_atomic(&copy, bytes)?;
    let mut line = json!({
        "at": now.as_secs(),
        "language": language.id,
        "verdict": name,
        "limitMs": limits.time_ms,
        "limitMb": limits.memory_mb,
        "copy": copy.file_name().map(|f| f.to_string_lossy().into_owned()),
    });
    if let Verdict::Accepted {
        tests,
        max_ms,
        peak_mb,
    } = verdict
    {
        line["tests"] = json!(tests);
        line["maxMs"] = json!(max_ms);
        if let Some(mb) = peak_mb {
            line["peakMb"] = json!(mb);
        }
    }
    let log = dir.join("runs.jsonl");
    let mut out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| format!("cannot open {}: {e}", log.display()))?;
    writeln!(out, "{line}").map_err(|e| format!("cannot write {}: {e}", log.display()))
}

/// UTC calendar time `(year, month, day, hour, minute, second)` of a Unix time in seconds.
pub fn civil(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rem / 3600, rem % 3600 / 60, rem % 60)
}

/// `YYYYMMDD-HHMMSS-mmm` (UTC) of a time given in milliseconds since 1970.
fn stamp(millis: u128) -> String {
    let (year, month, day, hour, minute, second) = civil((millis / 1000) as i64);
    format!(
        "{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}-{:03}",
        millis % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_formats_utc_time() {
        assert_eq!(stamp(0), "19700101-000000-000");
        // 2024-02-29 12:34:56.789 UTC
        assert_eq!(stamp(1_709_210_096_789), "20240229-123456-789");
    }

    #[test]
    fn a_test_run_keeps_the_previous_save_as_a_copy() {
        let home = std::env::temp_dir().join(format!("whlah-saves-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let language = crate::language::default();
        let file = language.file_name("two-sum");
        let saved = latest_path(&home, language, &file);
        fs::create_dir_all(saved.parent().unwrap()).unwrap();
        fs::write(&saved, "old").unwrap();
        let answer = home.join(&file);
        fs::write(&answer, "new").unwrap();
        let limits = Limits {
            time_ms: 1000,
            memory_mb: 256,
        };
        let verdict = Verdict::NotJudged {
            checker: "c".into(),
        };
        record(
            &home,
            1,
            language,
            &file,
            (&answer, b"new"),
            &verdict,
            limits,
        )
        .unwrap();
        let mut texts: Vec<String> = fs::read_dir(home.join("history/1"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x == language.extension)
            })
            .map(|e| fs::read_to_string(e.path()).unwrap())
            .collect();
        texts.sort();
        assert_eq!(texts, vec!["new", "old"]);
        assert_eq!(fs::read_to_string(&saved).unwrap(), "new");
        let _ = fs::remove_dir_all(&home);
    }
}
