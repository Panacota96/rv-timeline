//! `verify-log`: the audit chain, its RFC 3161 timestamps and — because a hash chain alone cannot show that
//! entries were removed from its end — a truncation check against the records kept outside the log:
//!
//! * the timestamp: `timestamp-<seq>.json` names the entry it covers (`covers_seq`) and the token signs that
//!   entry's hash, so the log must still contain that entry with that hash;
//! * the case log: for a run inside a case folder (`<CASE>/runs/<tool>/<RUN-ID>/logs`), `run_finished` in
//!   `case-log.jsonl` records the run's final audit head and entry count (`audit_head`, `audit_entries`).
//!
//! Entries after the last anchored one cannot be proven complete; the report says how many there are.
//! Then every output file the log records (reports, hash register, environment.json, …) is re-hashed and compared
//! with the digests recorded (`outputs.rs`): an edited, deleted or replaced output is a problem.
//! Without a timestamp or a case record, truncation is not detectable and the report says so.
//! Same rules and wording as the Python profile (`core/verify.py`).
//!
//! The run's review log (`review.jsonl`, viewing after the run, see [`crate::review`]) is checked when it is
//! present: its own chain, its anchor to this run's `run_finished` entry, and every entry naming this run. An
//! edited review log, or one copied from another run, is a problem.

use crate::audit;
use crate::case::{CASE_FILE, CASE_LOG, normalize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Printed when nothing outside the log records its length.
pub const NO_ANCHOR: &str = "truncation not detectable without a timestamp or case record";

/// Printed when only a timestamp of an unchecked authority records the log's length.
pub const UNCONFIRMED_ANCHOR: &str = "truncation not excluded: the timestamp's authority was not checked against a trusted list (use --tsa-ca)";

/// What `verify-log` found.
#[derive(Clone, Debug, Default)]
pub struct LogVerification {
    pub path: PathBuf,
    /// Entries in the log (when the chain is intact).
    pub entries: u64,
    /// Anything here means exit 3 (broken chain, bad timestamp, truncation against a record).
    pub problems: Vec<String>,
    /// "timestamp <gen_time> by <tsa> covers entry #<seq>" for every timestamp.
    pub timestamps: Vec<String>,
    /// One line on truncation: what anchors the end of the log, or [`NO_ANCHOR`].
    pub truncation: String,
    pub warnings: Vec<String>,
    /// Entries of the run's `review.jsonl` when it is present and verifies (None when there is none).
    pub review_entries: Option<u64>,
    /// The re-hash of the outputs the log records (None when the chain is broken: nothing it records is trusted).
    pub outputs: Option<crate::outputs::OutputsCheck>,
}

fn read_entries(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// `<CASE>` and the run folder name when `log_dir` is `<CASE>/runs/<tool>/<RUN-ID>/logs`.
pub fn case_of_log_dir(log_dir: &Path) -> Option<PathBuf> {
    let abs = normalize(log_dir);
    if abs.file_name()? != "logs" {
        return None;
    }
    let runs = abs.parent()?.parent()?.parent()?;
    if runs.file_name()? != "runs" {
        return None;
    }
    let root = runs.parent()?;
    // A link is no case file: it is not followed.
    std::fs::symlink_metadata(root.join(CASE_FILE))
        .is_ok_and(|m| m.is_file())
        .then(|| root.to_path_buf())
}

/// A run folder of a case whose case.json is a link, no file or not readable: the comparison with the case log is not
/// made, and that is said.
fn unreadable_case_file(log_dir: &Path) -> Option<String> {
    let abs = normalize(log_dir);
    let runs = abs.parent()?.parent()?.parent()?;
    if abs.file_name()? != "logs" || runs.file_name()? != "runs" {
        return None;
    }
    let what = match std::fs::symlink_metadata(runs.parent()?.join(CASE_FILE)) {
        Ok(m) if m.is_file() => return None,
        Ok(_) => "is a link or not a regular file".to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => format!("cannot be read ({e})"),
    };
    Some(format!(
        "{CASE_FILE} {what}: this log was not compared with the case log"
    ))
}

fn entries_count(n: u64) -> String {
    if n == 1 {
        "1 entry".into()
    } else {
        format!("{} entries", n)
    }
}

/// Verifies `path` (an audit.jsonl). Err only when the log cannot be opened. The TSA's CMS signature of
/// every timestamp token is checked; its certificate chain is not (see [`verify_log_with`]).
pub fn verify_log(path: &Path) -> Result<LogVerification, String> {
    verify_log_with(path, None)
}

/// Like [`verify_log`]; with `tsa_anchors` (a CA bundle, `--tsa-ca`) the TSA certificate chain of every
/// timestamp token is also validated up to one of them at the token's genTime (revocation is not checked).
pub fn verify_log_with(
    path: &Path,
    tsa_anchors: Option<&[x509_cert::Certificate]>,
) -> Result<LogVerification, String> {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut v = LogVerification {
        path: path.to_path_buf(),
        ..Default::default()
    };
    match audit::verify(path) {
        Ok(0) => {
            v.problems.push(
                "the log has no entries: a run writes at least one, so they were removed".into(),
            );
            return Ok(v);
        }
        Ok(n) => v.entries = n,
        Err(p) if p.len() == 1 && p[0].starts_with("cannot open") => return Err(p[0].clone()),
        Err(p) => {
            v.problems = p;
            return Ok(v);
        }
    }
    // One streaming pass: entry heads and the outputs index, never every parsed entry (QA F2).
    let crate::outputs::AuditScan { heads, index, .. } = crate::outputs::scan_audit(path, &[]);
    let n = v.entries;
    let tokens = crate::trust::verify_timestamps_with(path, tsa_anchors);
    v.problems.extend(tokens.problems);

    // Anchors: (entry number, what vouches for it). The tokens are driven by the log's timestamp_obtained
    // entries (a recorded token whose .tsr or metadata is missing is a problem, never skipped); a covered entry
    // beyond the log's end is reported by verify_timestamps_with ("truncated: … which is not in the log").
    // A token whose authority was not checked against a trusted list anchors nothing: anyone can make one.
    let mut anchors: Vec<(u64, String)> = tokens
        .covers
        .iter()
        .filter(|(seq, _)| tsa_anchors.is_some() && *seq <= n)
        .map(|(seq, file)| {
            (
                *seq,
                format!("the RFC 3161 timestamp ({})", file.replace(".tsr", ".json")),
            )
        })
        .collect();
    let unconfirmed = tsa_anchors.is_none() && !tokens.covers.is_empty();
    // One line per token: with what its TSA signature and chain check established when every token verified.
    v.timestamps = if tokens.tokens.len() == tokens.listed.len() {
        tokens.tokens
    } else {
        tokens.listed
    };

    if let Some(e) = unreadable_case_file(&dir) {
        v.warnings.push(e);
    }
    if let Some(case) = case_of_log_dir(&dir) {
        case_anchor(&case, &heads, n, &mut v, &mut anchors);
    }
    // The review log (viewing after the run): chain integrity and the link to this run's audit chain.
    match crate::review::verify(&dir) {
        Ok(r) => v.review_entries = r,
        Err(p) => v
            .problems
            .extend(p.into_iter().map(|x| format!("review.jsonl: {x}"))),
    }
    let outputs = index.verify(&crate::outputs::RunLayout::of_log_dir(&dir));
    v.problems
        .extend(outputs.problems.iter().map(ToString::to_string));
    v.warnings.extend(outputs.extra_lines());
    v.outputs = Some(outputs);

    v.truncation = match anchors.iter().max_by_key(|(s, _)| *s) {
        None if unconfirmed => UNCONFIRMED_ANCHOR.to_string(),
        None => NO_ANCHOR.to_string(),
        Some((s, by)) if *s == n => {
            format!("truncation: the final entry #{} is anchored by {}", n, by)
        }
        Some((s, by)) => {
            let later: Vec<&str> = heads
                .iter()
                .filter(|e| e.seq > *s)
                .map(|e| e.action.as_str())
                .collect();
            format!(
                "truncation: entries up to #{} are anchored by {}; {} after it ({}) cannot be proven complete",
                s,
                by,
                entries_count(n - s),
                later.join(", ")
            )
        }
    };
    Ok(v)
}

/// Compares the end of the run's log with run_finished in the case log.
fn case_anchor(
    case: &Path,
    heads: &[crate::outputs::EntryHead],
    n: u64,
    v: &mut LogVerification,
    anchors: &mut Vec<(u64, String)>,
) {
    let case_log = match crate::casepath::without_links(case, CASE_LOG) {
        Ok(p) => p,
        Err(e) => {
            v.problems.push(format!("case log: {e}"));
            return;
        }
    };
    if audit::verify(&case_log).is_err() {
        v.problems.push(format!(
            "{} is broken (run verify-case): it cannot vouch for this log's length",
            case_log.display()
        ));
        return;
    }
    let run_id = heads.first().map(|e| e.run_id.clone()).unwrap_or_default();
    let folder = normalize(&v.path)
        .ancestors()
        .nth(2)
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    if !crate::case::same_path(&folder, &run_id) {
        v.problems.push(format!(
            "the log is of run {run_id}, but it lies in the folder of run {folder}"
        ));
        return;
    }
    let case_entries = read_entries(&case_log);
    let mine = |action: &str| {
        case_entries
            .iter()
            .find(|e| e["action"] == action && e["run_id"].as_str() == Some(run_id.as_str()))
    };
    let Some(fin) = mine("run_finished") else {
        v.warnings.push(if mine("run_started").is_some() {
            format!(
                "the case log has no run_finished for run {} (still running, or interrupted)",
                run_id
            )
        } else {
            format!("run {} is not announced in the case log", run_id)
        });
        return;
    };
    let recorded = fin["details"]["audit_entries"].as_u64().unwrap_or(0);
    if recorded == 0 {
        v.warnings.push(format!(
            "run_finished of run {run_id} in the case log records no end of its log: not compared"
        ));
        return;
    }
    if recorded > n {
        v.problems.push(format!(
            "truncated: the case log records {} entries at run_finished, but the log ends at entry #{}",
            recorded, n
        ));
        return;
    }
    let at = heads.iter().find(|e| e.seq == recorded);
    if at.map(|e| e.entry_hash.as_str()) != fin["details"]["audit_head"].as_str() {
        v.problems.push(format!(
            "entry #{} is not the audit head recorded in the case log at run_finished",
            recorded
        ));
        return;
    }
    for later in heads.iter().filter(|e| e.seq > recorded) {
        if later.action != "timestamp_obtained" {
            v.problems.push(format!(
                "entry #{} ({}) was appended after run_finished",
                later.seq, later.action
            ));
        }
    }
    anchors.push((recorded, "the case log (run_finished)".into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn log(dir: &Path, n: usize) -> PathBuf {
        let mut l = audit::AuditLog::create(dir, "RUN-1", "t").unwrap();
        for i in 0..n {
            l.record("step", None, json!({"i": i})).unwrap();
        }
        dir.join("audit.jsonl")
    }

    fn drop_last(p: &Path) {
        let text = std::fs::read_to_string(p).unwrap();
        let mut lines: Vec<&str> = text.lines().collect();
        lines.pop();
        std::fs::write(p, format!("{}\n", lines.join("\n"))).unwrap();
    }

    #[test]
    fn review_log_is_counted_and_an_edited_or_misplaced_one_fails() {
        let d = tempfile::tempdir().unwrap();
        let mut l = audit::AuditLog::create(d.path(), "RUN-1", "t").unwrap();
        l.record("run_started", None, json!({})).unwrap();
        l.record("run_finished", None, json!({})).unwrap();
        let p = d.path().join("audit.jsonl");
        assert_eq!(verify_log(&p).unwrap().review_entries, None);
        for f in ["a", "b"] {
            crate::review::append(d.path(), "Ana", "ui_timeline_viewed", json!({"file": f}))
                .unwrap();
        }
        let v = verify_log(&p).unwrap();
        assert!(v.problems.is_empty(), "{:?}", v.problems);
        assert_eq!(v.review_entries, Some(2));

        // Edited.
        let review = d.path().join(crate::review::REVIEW_FILE);
        let good = std::fs::read_to_string(&review).unwrap();
        std::fs::write(&review, good.replace("\"file\":\"b\"", "\"file\":\"c\"")).unwrap();
        let v = verify_log(&p).unwrap();
        assert!(
            v.problems
                .iter()
                .any(|x| x.starts_with("review.jsonl:") && x.contains("edited entry")),
            "{:?}",
            v.problems
        );
        assert_eq!(v.review_entries, None);

        // Misplaced: the same review log next to another run's audit log.
        let other = tempfile::tempdir().unwrap();
        let mut l = audit::AuditLog::create(other.path(), "RUN-2", "t").unwrap();
        l.record("run_started", None, json!({})).unwrap();
        l.record("run_finished", None, json!({})).unwrap();
        std::fs::write(other.path().join(crate::review::REVIEW_FILE), &good).unwrap();
        let v = verify_log(&other.path().join("audit.jsonl")).unwrap();
        assert!(
            v.problems.iter().any(|x| x.contains("not anchored")),
            "{:?}",
            v.problems
        );
    }

    #[test]
    fn standalone_log_without_records_says_truncation_is_not_detectable() {
        let d = tempfile::tempdir().unwrap();
        let p = log(d.path(), 3);
        drop_last(&p);
        let v = verify_log(&p).unwrap();
        assert!(v.problems.is_empty());
        assert_eq!(v.entries, 2);
        assert_eq!(v.truncation, NO_ANCHOR);
        assert!(verify_log(&d.path().join("missing.jsonl")).is_err());
    }

    #[test]
    fn timestamp_covering_a_removed_entry_reports_truncation() {
        let d = tempfile::tempdir().unwrap();
        let p = log(d.path(), 4);
        let head = audit::heads(&p)[&3].clone();
        let meta = json!({"tsa": "test", "gen_time": "2026-01-01T00:00:00Z", "covers_seq": 3, "head": head,
                          "token_sha256": "", "file": "timestamp-00003.tsr"});
        std::fs::write(d.path().join("timestamp-00003.json"), meta.to_string()).unwrap();
        // The anchor itself (entry #3) is intact: only #4 is beyond it.
        let v = verify_log(&p).unwrap();
        // Nobody vouches for the authority of this token: it is no anchor.
        assert_eq!(v.truncation, UNCONFIRMED_ANCHOR);
        drop_last(&p);
        drop_last(&p);
        let v = verify_log(&p).unwrap();
        assert!(
            v.problems
                .iter()
                .any(|x| x.starts_with("truncated: timestamp-00003.tsr covers entry #3")),
            "{:?}",
            v.problems
        );
    }
}
