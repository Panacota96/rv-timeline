//! Source readers, one per Rakvor tool. Each turns a verified run's audited outputs into [`TimeEvent`]s.
//! Discovery and verification of runs live here too: [`discover_runs`] lists the case's runs and [`verify_run`]
//! checks the audit chain and marks excluded runs before any reader sees them.
//!
//! ```text
//! case.json + case-log.jsonl ──► discover_runs ──► RunRef × n (announced runs, then unannounced folders)
//! RunRef ──► verify_run:  run_dir safe & readable ─► audit chain (canonical JSON, prev/entry hash, seq)
//!                         ─► run_finished (audit, case log: completed) ─► case-log chain + audit head anchored
//!                         ─► reader exists / version supported ─► every recorded digest, timestamp tokens
//! verified RunRef ──► reader (only files the audit log lists, digest re-checked) ──► TimeEvent × n
//! ```
//!
//! Exclusion reasons: `unreadable`, `chain_broken`, `not_finished`, `unsupported_tool`, `unsupported_version`,
//! `digest_mismatch`, `timestamp_invalid` (i18n `exclusion.<reason>`).

pub mod avauth;
pub mod certcheck;
pub mod hashinv;
pub mod imgauth;
pub mod mailauth;
pub mod pdfauth;
pub mod rsmf;
pub mod timefmt;

use crate::audit::{GENESIS, entry_hash};
use crate::casepath::safe_run_dir;
use crate::casepath::{list, run_folder, without_links};
use crate::hash::{HashAlgo, hash_bytes};
use crate::model::{
    Exclusion, ItemRef, ReadError, RunRef, RunStatus, SourceReader, SourceRef, TimeEvent, ZoneInfo,
};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use timefmt::Parsed;

/// The case-folder schema this version reads.
pub const CASE_SCHEMA: &str = "rakvor.case/1";
/// Longest detail value kept in an event (characters).
pub const MAX_DETAIL: usize = 200;

/// What a reader got from one run: the events, and the times it could not parse (skipped, never invented).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadOutcome {
    pub events: Vec<TimeEvent>,
    /// Number of time values skipped because they did not parse.
    pub skipped: u64,
    /// One line per skipped value (`file pointer: "value"`), capped at [`MAX_WARNINGS`].
    pub warnings: Vec<String>,
    /// Input entries (links, junctions, special files) the source run recorded as skipped, not examined.
    pub input_skipped: u64,
    /// Their paths, capped at [`MAX_WARNINGS`].
    pub input_skipped_paths: Vec<String>,
}

pub const MAX_WARNINGS: usize = 100;

type ReadFn = fn(&Path, &RunRef) -> Result<ReadOutcome, ReadError>;

/// `major.minor` versions a reader supports.
type Versions = &'static [(u64, u64)];

/// (tool, supported major.minor versions, reader function). A minor release of a source tool that keeps its
/// output formats is added here (rv-hashinv 0.5 only added the `collection_linked` audit entry and two finding
/// codes; its hashes.csv, registry rows and reports are unchanged. The release-check minors of 2026-11-22 —
/// rv-hashinv 0.6, rv-pdfauth 0.5, rv-imgauth 0.4, rv-rsmf 0.4, rv-mailauth 0.3, rv-certcheck 0.3, rv-avauth 0.3 —
/// only added `update-check` and the GUI's start-up banner). All four of rv-hashinv 0.7, rv-rsmf 0.5, rv-mailauth 0.4 and
/// rv-avauth 0.4 added in-app help (`ui_help_*`). HashInv also lists missing Triage package outputs in
/// `collection_linked`. rv-pdfauth 0.6, rv-imgauth 0.5 and rv-certcheck 0.4 added the same help, and like rv-rsmf 0.5
/// they record links skipped in the input (`input_entry_skipped`, a count in statistics.json). None of these actions
/// supplies timeline events; skipped links are counted and shown as `TL_INPUT_SKIPPED`. In 0.5, rv-avauth and rv-certcheck
/// name findings on screen, reject output folders inside the evidence and check cases more strictly. rv-avauth
/// keeps the same `metadata.json` and audit actions. rv-certcheck checks revocation and timestamps more strictly
/// but keeps the `chain.json` field names and time format we read. Unsettled revocation is `unknown` (no
/// `cert.revoked` event). Serials keep a leading zero and negative serials start with `-`.
/// rv-rsmf 0.6 keeps the same fields and time formats in trace.json and conversions.json. It now records
/// conversions stopped by the user as cancelled, so we exclude those runs as `not_finished`.
/// The `source-versions` workflow fails when the latest release of a source tool is not listed.
const TABLE: [(&str, Versions, ReadFn); 7] = [
    (
        "rv-hashinv",
        &[(0, 4), (0, 5), (0, 6), (0, 7)],
        hashinv::read,
    ),
    ("rv-pdfauth", &[(0, 4), (0, 5), (0, 6)], pdfauth::read),
    ("rv-imgauth", &[(0, 3), (0, 4), (0, 5)], imgauth::read),
    ("rv-rsmf", &[(0, 3), (0, 4), (0, 5), (0, 6)], rsmf::read),
    ("rv-mailauth", &[(0, 2), (0, 3), (0, 4)], mailauth::read),
    (
        "rv-certcheck",
        &[(0, 2), (0, 3), (0, 4), (0, 5)],
        certcheck::read,
    ),
    ("rv-avauth", &[(0, 2), (0, 3), (0, 4), (0, 5)], avauth::read),
];

/// `major.minor` of a semver string (`0.4.1`, `0.4.1-rc.1`).
fn major_minor(v: &str) -> Option<(u64, u64)> {
    let mut it = v.trim().split(['.', '-', '+']);
    let ma = it.next()?.parse().ok()?;
    let mi = it.next()?.parse().ok()?;
    // A patch number is required: "0.4" alone is not a released version.
    it.next()?.parse::<u64>().ok()?;
    Some((ma, mi))
}

/// One reader of the built-in table.
pub struct TableReader {
    tool: &'static str,
    versions: Versions,
    read: ReadFn,
}

impl SourceReader for TableReader {
    fn tool(&self) -> &'static str {
        self.tool
    }
    fn supports(&self, tool_version: &str) -> bool {
        major_minor(tool_version).is_some_and(|v| self.versions.contains(&v))
    }
    fn read(&self, case_dir: &Path, run: &RunRef) -> Result<Vec<TimeEvent>, ReadError> {
        (self.read)(case_dir, run).map(|o| o.events)
    }
}

/// All readers built into this version.
pub fn all() -> Vec<Box<dyn SourceReader>> {
    TABLE
        .iter()
        .map(|(tool, versions, read)| {
            Box::new(TableReader {
                tool,
                versions,
                read: *read,
            }) as Box<dyn SourceReader>
        })
        .collect()
}

/// `supports` ranges as text, for the reports (`rv-imgauth 0.3.x`).
pub fn supported_versions() -> Vec<(String, String)> {
    TABLE
        .iter()
        .map(|(t, vs, _)| {
            let list: Vec<String> = vs.iter().map(|(a, b)| format!("{a}.{b}.x")).collect();
            (t.to_string(), list.join(", "))
        })
        .collect()
}

/// Like [`read_run`] with the skipped-time count and warnings (built-in readers only).
pub fn read_run_outcome(case_dir: &Path, run: &RunRef) -> Result<ReadOutcome, ReadError> {
    match TABLE.iter().find(|(t, _, _)| *t == run.tool) {
        Some((_, vs, f)) if major_minor(&run.tool_version).is_some_and(|v| vs.contains(&v)) => {
            f(case_dir, run)
        }
        Some(_) => Err(err("unsupported_version", &run.tool_version)),
        None => Err(err("unsupported_tool", &run.tool)),
    }
}

pub(crate) fn err(reason: &str, detail: impl Into<String>) -> ReadError {
    ReadError {
        reason: reason.into(),
        detail: detail.into(),
    }
}

fn read_json_file(case_dir: &Path, rel: &str) -> Result<Value, String> {
    let p = &without_links(case_dir, rel)?;
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: not valid JSON ({e})", p.display()))
}

/// An output path recorded in an audit log, accepted only when it is relative, uses forward slashes, has no `..`,
/// root, drive or empty component, and no `:` (drive letters, NTFS alternate streams).
fn safe_rel(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.contains(['\\', ':'])
        && rel
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..")
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// `path` resolved (symlinks followed) when it stays inside `root` (already canonical); a symlink or junction
/// that leads out of the case folder is refused.
fn contained(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let real = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if real.starts_with(root) {
        Ok(real)
    } else {
        Err(format!(
            "{}: resolves outside the case folder (symlink or junction), not read",
            path.display()
        ))
    }
}

/// Entries of a JSON Lines file with their 1-based line numbers.
type Entries = Vec<(usize, Map<String, Value>)>;

/// JSON Lines with their 1-based line numbers. Blank lines are skipped; a line that is not a JSON object is an
/// error (the chain check would fail on it anyway).
fn read_jsonl(p: &Path) -> Result<(Entries, Vec<u8>), String> {
    let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| format!("{}: not UTF-8", p.display()))?;
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(l) {
            Ok(Value::Object(m)) => out.push((i + 1, m)),
            _ => return Err(format!("line {} is not a JSON object", i + 1)),
        }
    }
    Ok((out, bytes))
}

/// Why `first`, the first entry of the log in the folder of `run`, is not of that run. On Windows `runs/<tool>/r1` and
/// `runs/<TOOL>/R1` open one folder: without this, a false announcement would have the run read twice.
fn other_run(first: &Map<String, Value>, run: &RunRef) -> Option<String> {
    let said = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let id = first.get("run_id").map(said).unwrap_or_default();
    let tool = first.get("details").map(|d| said(&d["tool"]));
    // A first entry without a tool is judged by its run ID alone.
    let tool = tool.filter(|t| !t.is_empty()).unwrap_or(run.tool.clone());
    (id != run.run_id || tool != run.tool).then(|| {
        format!(
            "logs/audit.jsonl is of run {id:?} of {tool}, not of {:?} of {}",
            run.run_id, run.tool
        )
    })
}

/// Hash chain of an audit.jsonl or case-log.jsonl (the shared rule: `entry_hash` = SHA-256 of the canonical JSON
/// of the entry without `entry_hash`; `prev_entry_hash` = previous `entry_hash`, 64 zeros first; `seq` = 1, 2, …).
fn check_chain(entries: &[(usize, Map<String, Value>)]) -> Result<(), String> {
    let mut prev = GENESIS.to_string();
    for (n, (line, e)) in entries.iter().enumerate() {
        if e.get("seq").and_then(Value::as_u64) != Some(n as u64 + 1) {
            return Err(format!("line {line}: seq is not {}", n + 1));
        }
        if e.get("prev_entry_hash").and_then(Value::as_str) != Some(prev.as_str()) {
            return Err(format!(
                "line {line}: prev_entry_hash does not match the entry before"
            ));
        }
        let h = e
            .get("entry_hash")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if entry_hash(e) != h {
            return Err(format!(
                "line {line}: entry_hash does not match its content"
            ));
        }
        prev = h.to_string();
    }
    Ok(())
}

/// A field of an audit or case-log entry, `Null` when absent. (Indexing a `Map` with `[]` panics on a missing key;
/// an adversary can delete any key of a re-sealed entry.)
pub(crate) fn at<'a>(e: &'a Map<String, Value>, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    e.get(key).unwrap_or(&NULL)
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// Why a listed run may not be read, or None. Asked before a run is skipped or opened: its folder must be the one of
/// the tool and run that the case log names, with no link on the way. A tool folder stands for the runs below it that
/// could not be listed.
pub fn refused(case_dir: &Path, run: &RunRef) -> Option<ReadError> {
    let bad = |e: String| err("unreadable", format!("{}: {e}", run.run_dir));
    if safe_run_dir(&format!("{}/-", run.run_dir)) {
        let why = match without_links(case_dir, &run.run_dir) {
            Err(e) => e,
            Ok(dir) => match list(&dir) {
                Err(e) => format!("cannot be listed ({e})"),
                Ok(_) => "is not runs/<tool>/<run>".into(),
            },
        };
        return Some(bad(why));
    }
    // Not compared when empty: the same run would be read once more.
    if run.tool.is_empty() || run.run_id.is_empty() {
        return Some(bad("the case log names no tool or no run ID for it".into()));
    }
    run_folder(case_dir, &run.run_dir, &run.tool, &run.run_id)
        .and_then(|_| without_links(case_dir, &format!("{}/logs/audit.jsonl", run.run_dir)))
        .err()
        .map(bad)
}

/// Lists every run recorded in the case folder: runs announced by `run_started` in case-log.jsonl (in log
/// order), then run folders under runs/<tool>/<run>/ the log does not announce. Status is still unchecked
/// (`Verified` until [`verify_run`] says otherwise). Err when the folder is not a `rakvor.case/1` case folder.
pub fn discover_runs(case_dir: &Path) -> Result<Vec<RunRef>, ReadError> {
    let case = read_json_file(case_dir, "case.json").map_err(|e| err("unreadable", e))?;
    if case["schema"] != CASE_SCHEMA {
        return Err(err(
            "unreadable",
            format!("case.json: schema {} is not {CASE_SCHEMA}", case["schema"]),
        ));
    }
    let mut runs: Vec<RunRef> = Vec::new();
    if let Ok((log, _)) = without_links(case_dir, "case-log.jsonl").and_then(|p| read_jsonl(&p)) {
        for (_, e) in &log {
            if e.get("action").and_then(Value::as_str) != Some("run_started") {
                continue;
            }
            let d = &at(e, "details");
            let run_dir = s(&d["run_dir"]).to_string();
            // The same folder under another tool or run is a second run: `refused` names it.
            let (tool, id) = (s(&d["tool"]), s(at(e, "run_id")));
            if runs
                .iter()
                .any(|r| r.run_dir == run_dir && r.tool == tool && r.run_id == id)
            {
                continue;
            }
            runs.push(RunRef {
                tool: s(&d["tool"]).to_string(),
                tool_version: s(&d["version"]).to_string(),
                run_id: e
                    .get("run_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                run_dir,
                ..Default::default()
            });
        }
    }
    let mut extra = Vec::new();
    let runs_dir = without_links(case_dir, "runs").map_err(|e| err("unreadable", e))?;
    // A link in the place of a folder is listed, not followed: reading it says so.
    let folder_or_link =
        |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_dir() || t.is_symlink());
    for t in list(&runs_dir).map_err(|e| err("unreadable", format!("runs: {e}")))? {
        if !folder_or_link(&t) {
            continue;
        }
        let tool = t.file_name().to_string_lossy().into_owned();
        let entries = match t.file_type() {
            Ok(k) if k.is_symlink() => None,
            _ => list(&t.path()).ok(),
        };
        let Some(entries) = entries else {
            extra.push(RunRef {
                run_dir: format!("runs/{tool}"),
                tool,
                ..Default::default()
            });
            continue;
        };
        for r in entries {
            if !folder_or_link(&r) {
                continue;
            }
            let run_id = r.file_name().to_string_lossy().into_owned();
            let run_dir = format!("runs/{tool}/{run_id}");
            if runs.iter().any(|x| x.run_dir == run_dir) {
                continue;
            }
            let version = without_links(case_dir, &format!("{run_dir}/logs/audit.jsonl"))
                .and_then(|p| read_jsonl(&p))
                .ok()
                .and_then(|(l, _)| {
                    l.into_iter()
                        .find(|(_, e)| {
                            e.get("action").and_then(Value::as_str) == Some("run_started")
                        })
                        .map(|(_, e)| s(&at(&e, "details")["version"]).to_string())
                })
                .unwrap_or_default();
            extra.push(RunRef {
                tool: tool.clone(),
                tool_version: version,
                run_id,
                run_dir,
                ..Default::default()
            });
        }
    }
    extra.sort_by(|a, b| a.run_dir.cmp(&b.run_dir));
    runs.extend(extra);
    Ok(runs)
}

fn exclude(mut run: RunRef, e: ReadError) -> RunRef {
    run.status = RunStatus::Excluded;
    run.events = 0;
    run.exclusion = Some(Exclusion {
        reason: e.reason,
        detail: e.detail,
    });
    run
}

/// Verifies one run (finished, audit chain intact, outputs' digests as logged); excluded runs get their reason.
pub fn verify_run(case_dir: &Path, run: RunRef) -> RunRef {
    match check_run(case_dir, &run) {
        Ok((audit_sha256, review_problem)) => RunRef {
            status: RunStatus::Verified,
            exclusion: None,
            audit_sha256,
            review_problem,
            ..run
        },
        Err(e) => exclude(run, e),
    }
}

/// The SHA-256 of the audit log that was checked, and what is wrong with the review log.
fn check_run(case_dir: &Path, run: &RunRef) -> Result<(String, Option<String>), ReadError> {
    let data = RunData::load(case_dir, run)?;
    // Finished, in the run's own audit log.
    let fin = data
        .audit
        .iter()
        .rev()
        .find(|(_, e)| e.get("action").and_then(Value::as_str) == Some("run_finished"))
        .ok_or_else(|| err("not_finished", "logs/audit.jsonl has no run_finished entry"))?;
    if at(&fin.1, "details")["cancelled"] == Value::Bool(true) {
        return Err(err("not_finished", "the run was cancelled"));
    }
    // The case log: intact, announces the run as completed, and holds the run's final audit head.
    let (log, _) = without_links(case_dir, "case-log.jsonl")
        .and_then(|p| read_jsonl(&p))
        .map_err(|e| err("unreadable", format!("case-log.jsonl: {e}")))?;
    check_chain(&log).map_err(|e| err("chain_broken", format!("case-log.jsonl {e}")))?;
    let announced = log.iter().any(|(_, e)| {
        e.get("action").and_then(Value::as_str) == Some("run_started")
            && s(&at(e, "details")["run_dir"]) == run.run_dir
    });
    if !announced {
        return Err(err(
            "not_finished",
            "the case log does not announce this run folder (run_started missing)",
        ));
    }
    let finished = log
        .iter()
        .rev()
        .find(|(_, e)| {
            e.get("action").and_then(Value::as_str) == Some("run_finished")
                && s(&at(e, "details")["run_dir"]) == run.run_dir
        })
        .ok_or_else(|| {
            err(
                "not_finished",
                "the case log has no run_finished for this run",
            )
        })?;
    let d = at(&finished.1, "details");
    let exit_failed = d["exit_code"].as_i64().is_some_and(|c| c != 0);
    if s(&d["status"]) != "completed" || exit_failed {
        return Err(err(
            "not_finished",
            format!("case log status: {}", d["status"].as_str().unwrap_or("?")),
        ));
    }
    let n = d["audit_entries"].as_u64().unwrap_or(0) as usize;
    let head = s(&d["audit_head"]);
    match data.audit.get(n.wrapping_sub(1)) {
        Some((_, e)) if n > 0 && e.get("entry_hash").and_then(Value::as_str) == Some(head) => {}
        _ => {
            return Err(err(
                "chain_broken",
                format!(
                    "the audit head recorded in the case log is not entry #{n} of logs/audit.jsonl"
                ),
            ));
        }
    }
    if let Some((line, e)) = data.audit[n..].iter().find(|(_, e)| {
        !e.get("action")
            .and_then(Value::as_str)
            .is_some_and(|a| a.starts_with("timestamp_"))
    }) {
        return Err(err(
            "chain_broken",
            format!(
                "logs/audit.jsonl line {line}: {} after the recorded end of the run",
                s(at(e, "action"))
            ),
        ));
    }
    // A reader for this tool and version.
    match TABLE.iter().find(|(t, _, _)| *t == run.tool) {
        None => return Err(err("unsupported_tool", &run.tool)),
        Some((_, vs, _)) if !major_minor(&run.tool_version).is_some_and(|v| vs.contains(&v)) => {
            return Err(err("unsupported_version", &run.tool_version));
        }
        _ => {}
    }
    // The version announced in the case log is the one the run recorded.
    let started = data
        .audit
        .iter()
        .find(|(_, e)| e.get("action").and_then(Value::as_str) == Some("run_started"));
    if let Some((_, e)) = started
        && s(&at(e, "details")["version"]) != run.tool_version
    {
        return Err(err(
            "unsupported_version",
            format!(
                "case log says {}, the run's audit log says {}",
                run.tool_version,
                s(&at(e, "details")["version"])
            ),
        ));
    }
    // Every machine-readable output (the files readers read) still has its recorded digest. A missing one is named by
    // verify-log below, with the other outputs.
    for rel in data.digests.keys() {
        if std::fs::symlink_metadata(data.dir.join(rel)).is_err() {
            continue;
        }
        if [".json", ".csv", ".jsonl"].iter().any(|x| rel.ends_with(x)) {
            data.check_file(rel)?;
        }
    }
    // The suite's full verify-log, as in RV Report: every recorded output, reports included, and the timestamp tokens.
    let v = crate::verify::verify_log(&data.dir.join("logs").join("audit.jsonl"))
        .map_err(|e| err("unreadable", e))?;
    let (review, problems): (Vec<String>, Vec<String>) = v
        .problems
        .into_iter()
        .partition(|p| p.starts_with("review.jsonl: "));
    if !problems.is_empty() {
        // Every problem is named; the reason is the first of these that applies.
        let token = |p: &String| p.contains("timestamp") || p.contains("token");
        let reason = if v.outputs.is_some_and(|o| !o.problems.is_empty()) {
            "digest_mismatch"
        } else if problems
            .iter()
            .any(|p| p.starts_with("truncated") || !token(p))
        {
            "chain_broken"
        } else {
            "timestamp_invalid"
        };
        return Err(err(reason, problems.join("; ")));
    }
    let review = (!review.is_empty()).then(|| review.join("; "));
    Ok((data.audit_sha256, review))
}

/// An evidence item of a run, from its audit log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunItem {
    pub index: u64,
    pub path: String,
    pub evidence_id: String,
    pub sha256: String,
    /// (line, value) of `item_started.details.modified_utc`.
    pub modified: Option<(usize, String)>,
    /// `evidence_verified_against_case.match == false`: the copy this run examined did not match the registry.
    /// Every event of the item then carries `registry_match: differs` (see [`Emitter::push`]).
    pub case_mismatch: bool,
}

/// A run loaded for reading: its audit entries, the digests the audit log recorded per output file, its items.
pub struct RunData {
    pub run: RunRef,
    pub dir: PathBuf,
    /// The run folder with symlinks resolved; every file read must stay below it.
    pub root: PathBuf,
    pub audit: Vec<(usize, Map<String, Value>)>,
    pub audit_sha256: String,
    /// Output path relative to the run folder → {algorithm: hex}.
    pub digests: BTreeMap<String, BTreeMap<String, String>>,
    pub items: BTreeMap<u64, RunItem>,
    /// Output path → the `item` its `output_written` entry names (e.g. `<mbox>#2@1372` for a derived message).
    pub output_items: BTreeMap<String, String>,
    /// `input_entry_skipped` entries: their number, and the first [`MAX_WARNINGS`] paths.
    pub input_skipped: u64,
    pub input_skipped_paths: Vec<String>,
}

fn digest_map(v: &Value) -> BTreeMap<String, String> {
    let o = v
        .get("hashes")
        .or_else(|| v.get("digest"))
        .filter(|x| x.is_object())
        .unwrap_or(v);
    o.as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, _)| HashAlgo::parse(k).is_some())
                .filter_map(|(k, x)| x.as_str().map(|h| (k.clone(), h.to_ascii_lowercase())))
                .collect()
        })
        .unwrap_or_default()
}

/// The output files an audit entry records, with their digests (paths relative to the run folder).
fn recorded_outputs(e: &Map<String, Value>) -> Vec<(String, BTreeMap<String, String>)> {
    let d = e.get("details").cloned().unwrap_or(Value::Null);
    let item = e.get("item").and_then(Value::as_str).unwrap_or_default();
    let mut out = Vec::new();
    let mut files = |base: &str, files: &Value| {
        for (name, h) in files.as_object().into_iter().flatten() {
            out.push((format!("{base}{name}"), digest_map(h)));
        }
    };
    match e.get("action").and_then(Value::as_str).unwrap_or_default() {
        "item_reports_written" => files(&format!("reports/{}/", s(&d["folder"])), &d["files"]),
        "statistics_report_written" => files("reports/", &d["files"]),
        "output_written" if !s(&d["file"]).is_empty() => {
            out.push((format!("reports/{}", s(&d["file"])), digest_map(&d)))
        }
        "environment_recorded" => out.push(("logs/environment.json".into(), digest_map(&d))),
        "hash_register_written" => out.push(("logs/hashes.csv".into(), digest_map(&d))),
        "trace_written" | "rsmf_written" if !item.is_empty() => {
            out.push((format!("rsmf/{item}"), digest_map(&d)))
        }
        _ => {}
    }
    out.retain(|(p, h)| !h.is_empty() && safe_rel(p));
    out
}

impl RunData {
    /// Reads the run's audit log and checks its chain (`unreadable`, `chain_broken`).
    pub fn load(case_dir: &Path, run: &RunRef) -> Result<RunData, ReadError> {
        // Looked at before anything is opened: a link is not followed, wherever it leads.
        if let Some(e) = refused(case_dir, run) {
            return Err(e);
        }
        let dir = case_dir.join(&run.run_dir);
        // The run folder (and every file read below it) must resolve inside the case folder.
        let case_root = std::fs::canonicalize(case_dir)
            .map_err(|e| err("unreadable", format!("{}: {e}", case_dir.display())))?;
        let root = contained(&case_root, &dir).map_err(|e| err("unreadable", e))?;
        contained(&root, &dir.join("logs/audit.jsonl")).map_err(|e| err("unreadable", e))?;
        let (audit, bytes) = read_jsonl(&dir.join("logs/audit.jsonl")).map_err(|e| {
            if dir.join("logs/audit.jsonl").is_file() {
                err("chain_broken", format!("logs/audit.jsonl {e}"))
            } else {
                err("unreadable", e)
            }
        })?;
        if audit.is_empty() {
            return Err(err("unreadable", "logs/audit.jsonl is empty"));
        }
        let audit_sha256 = hash_bytes(&bytes, HashAlgo::Sha256);
        if !run.audit_sha256.is_empty() && run.audit_sha256 != audit_sha256 {
            return Err(err(
                "chain_broken",
                "logs/audit.jsonl changed after it was verified",
            ));
        }
        check_chain(&audit).map_err(|e| err("chain_broken", format!("logs/audit.jsonl {e}")))?;
        if let Some(e) = other_run(&audit[0].1, run) {
            return Err(err("unreadable", e));
        }
        let mut digests = BTreeMap::new();
        let mut items: BTreeMap<u64, RunItem> = BTreeMap::new();
        let mut output_items = BTreeMap::new();
        let mut input_skipped = 0u64;
        let mut input_skipped_paths = Vec::new();
        for (line, e) in &audit {
            for (p, h) in recorded_outputs(e) {
                if let Some(i) = e.get("item").and_then(Value::as_str)
                    && e.get("action").and_then(Value::as_str) == Some("output_written")
                {
                    output_items.insert(p.clone(), i.to_string());
                }
                digests.insert(p, h);
            }
            let d = &at(e, "details");
            if e.get("action").and_then(Value::as_str) == Some("input_entry_skipped") {
                input_skipped += 1;
                if input_skipped_paths.len() < MAX_WARNINGS {
                    input_skipped_paths.push(cap(s(&d["path"])));
                }
            }
            let Some(index) = d["index"].as_u64() else {
                continue;
            };
            let item = e.get("item").and_then(Value::as_str).unwrap_or_default();
            match e.get("action").and_then(Value::as_str).unwrap_or_default() {
                "item_started" => {
                    let it = items.entry(index).or_default();
                    it.index = index;
                    it.path = item.to_string();
                    if let Some(m) = d["modified_utc"].as_str() {
                        it.modified = Some((*line, m.to_string()));
                    }
                }
                "item_hashed" => {
                    let it = items.entry(index).or_default();
                    it.index = index;
                    if it.path.is_empty() {
                        it.path = item.to_string();
                    }
                    it.sha256 = s(&d["hashes"]["sha256"]).to_string();
                }
                "evidence_registered" | "evidence_verified_against_case" => {
                    let it = items.entry(index).or_default();
                    it.evidence_id = s(&d["evidence_id"]).to_string();
                    if d["match"] == Value::Bool(false) {
                        it.case_mismatch = true;
                    }
                }
                _ => {}
            }
        }
        Ok(RunData {
            run: run.clone(),
            dir,
            root,
            audit,
            audit_sha256,
            digests,
            items,
            output_items,
            input_skipped,
            input_skipped_paths,
        })
    }

    /// Checks one recorded output against the audit log; returns its bytes and SHA-256 (`unreadable` when it is
    /// missing or was never recorded, `digest_mismatch` when it changed).
    pub fn check_file(&self, rel: &str) -> Result<(Vec<u8>, String), ReadError> {
        let rec = self.digests.get(rel).ok_or_else(|| {
            err(
                "unreadable",
                format!("{rel}: not recorded in logs/audit.jsonl"),
            )
        })?;
        if !safe_rel(rel) {
            return Err(err(
                "unreadable",
                format!("{rel}: not a path inside the run folder"),
            ));
        }
        let path =
            without_links(&self.dir, rel).map_err(|e| err("unreadable", format!("{rel}: {e}")))?;
        let path = contained(&self.root, &path).map_err(|_| {
            err(
                "unreadable",
                format!("{rel}: resolves outside the run folder (symlink), not read"),
            )
        })?;
        let bytes = std::fs::read(path).map_err(|e| err("unreadable", format!("{rel}: {e}")))?;
        let mut checked = false;
        for (algo, want) in rec {
            if let Some(a) = HashAlgo::parse(algo) {
                if hash_bytes(&bytes, a) != *want {
                    return Err(err(
                        "digest_mismatch",
                        format!("{rel}: {algo} differs from logs/audit.jsonl"),
                    ));
                }
                checked = true;
            }
        }
        if !checked {
            return Err(err(
                "unreadable",
                format!("{rel}: no usable digest recorded"),
            ));
        }
        let sha = rec
            .get("sha256")
            .cloned()
            .unwrap_or_else(|| hash_bytes(&bytes, HashAlgo::Sha256));
        Ok((bytes, sha))
    }

    /// A recorded JSON output, digest checked. `Ok(None)` when the run did not record that file.
    pub fn json(&self, rel: &str) -> Result<Option<(Value, String)>, ReadError> {
        if !self.digests.contains_key(rel) {
            return Ok(None);
        }
        let (bytes, sha) = self.check_file(rel)?;
        let v = serde_json::from_slice(&bytes)
            .map_err(|e| err("unreadable", format!("{rel}: not valid JSON ({e})")))?;
        Ok(Some((v, sha)))
    }

    /// Recorded outputs whose path ends with `suffix`, in path order.
    pub fn outputs_ending(&self, suffix: &str) -> Vec<String> {
        self.digests
            .keys()
            .filter(|k| k.ends_with(suffix))
            .cloned()
            .collect()
    }

    /// The item an item folder (`reports/items/00003-x.jpg/…`) belongs to, by its index prefix. The tools name
    /// folders `{:05}-<name>`: at least five digits, more from item 100000 on, so the whole digit run before the
    /// first `-` is the index (taking exactly five would map `100000-…` to item 10000).
    pub fn item_of_folder(&self, rel: &str) -> Option<&RunItem> {
        let folder = rel.strip_prefix("reports/items/")?.split('/').next()?;
        self.items.get(&folder_index(folder)?)
    }

    pub fn source(&self, file: &str, file_sha256: &str, pointer: String) -> SourceRef {
        SourceRef {
            tool: self.run.tool.clone(),
            tool_version: self.run.tool_version.clone(),
            run_id: self.run.run_id.clone(),
            run_dir: self.run.run_dir.clone(),
            file: file.to_string(),
            file_sha256: file_sha256.to_string(),
            pointer,
        }
    }
}

impl RunItem {
    pub fn item_ref(&self, sub: &str) -> ItemRef {
        ItemRef {
            evidence_id: self.evidence_id.clone(),
            path: self.path.clone(),
            sub: sub.to_string(),
            sha256: self.sha256.clone(),
        }
    }
}

/// Escapes one JSON-pointer token (RFC 6901).
pub fn ptr(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn cap(v: &str) -> String {
    if v.chars().count() <= MAX_DETAIL {
        v.to_string()
    } else {
        let mut s: String = v.chars().take(MAX_DETAIL - 1).collect();
        s.push('…');
        s
    }
}

/// Collects a run's events with stable ids (`<tool>:<run_id>:<item>[/<sub>]:<kind>:<n>`; item = evidence id, else
/// `i<index>`, else `run`; `/<sub>` only for a sub-item; n from 0 per item/sub and kind in reading order, see
/// [`crate::model`]) and counts the values that did not parse.
pub struct Emitter<'a> {
    pub data: &'a RunData,
    counters: BTreeMap<(String, String), u32>,
    pub out: ReadOutcome,
}

/// One time value found in an output, before parsing.
pub struct Found<'a> {
    pub item: ItemRef,
    pub kind: &'a str,
    pub original: String,
    pub file: &'a str,
    pub file_sha256: &'a str,
    pub pointer: String,
    pub details: Vec<(&'a str, String)>,
}

impl<'a> Emitter<'a> {
    pub fn new(data: &'a RunData) -> Self {
        Emitter {
            data,
            counters: BTreeMap::new(),
            out: ReadOutcome {
                input_skipped: data.input_skipped,
                input_skipped_paths: data.input_skipped_paths.clone(),
                ..Default::default()
            },
        }
    }

    /// Adds the event when `parsed` is Some; otherwise counts a skipped value with a warning.
    pub fn push(&mut self, f: Found<'_>, parsed: Option<Parsed>) {
        let Some(p) = parsed else {
            self.out.skipped += 1;
            if self.out.warnings.len() < MAX_WARNINGS {
                self.out.warnings.push(format!(
                    "{} {}: {:?} is not a time this reader understands ({})",
                    f.file,
                    f.pointer,
                    cap(&f.original),
                    f.kind
                ));
            }
            return;
        };
        let sub = match f.item.sub.as_str() {
            "" => String::new(),
            x => format!("/{x}"),
        };
        let key = if !f.item.evidence_id.is_empty() {
            format!("{}{sub}", f.item.evidence_id)
        } else if f.item.path.is_empty() {
            "run".to_string()
        } else {
            let idx = self
                .data
                .items
                .values()
                .find(|i| i.path == f.item.path || f.item.path.starts_with(&format!("{}#", i.path)))
                .map(|i| i.index)
                .unwrap_or(0);
            format!("i{idx}{sub}")
        };
        let counter = self
            .counters
            .entry((key.clone(), f.kind.to_string()))
            .or_insert(0);
        let n = *counter;
        *counter += 1;
        let id = format!(
            "{}:{}:{}:{}:{}",
            self.data.run.tool, self.data.run.run_id, key, f.kind, n
        );
        let mut details: BTreeMap<String, String> = f
            .details
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (k.to_string(), cap(&v)))
            .collect();
        if p.zone == ZoneInfo::Unknown {
            details.insert("zone".into(), "unknown".into());
        }
        // The run examined a copy whose hashes differ from the case registry: its times describe that copy.
        let mismatch = self.data.items.values().any(|i| {
            i.case_mismatch
                && ((!f.item.evidence_id.is_empty() && i.evidence_id == f.item.evidence_id)
                    || (!f.item.path.is_empty() && i.path == f.item.path))
        });
        if mismatch {
            details.insert("registry_match".into(), "differs".into());
        }
        self.out.events.push(TimeEvent {
            id,
            utc_s: p.utc_s,
            utc_ns: p.utc_ns,
            zone: p.zone,
            offset_min: p.offset_min,
            precision: p.precision,
            original: f.original,
            kind: f.kind.to_string(),
            item: f.item,
            source: self.data.source(f.file, f.file_sha256, f.pointer),
            details,
        });
    }

    /// `run.started` / `run.finished` from the audit log (entry `ts_utc`), `run.timestamped` for each RFC 3161
    /// token over the log (`genTime`), and `fs.modified` for each item (`item_started.modified_utc`).
    pub fn audit_events(&mut self) {
        let data = self.data;
        let file = "logs/audit.jsonl";
        for (line, e) in &data.audit {
            let action = e.get("action").and_then(Value::as_str).unwrap_or_default();
            let (kind, value, pointer) = match action {
                "run_started" => ("run.started", s(at(e, "ts_utc")), "ts_utc"),
                "run_finished" => ("run.finished", s(at(e, "ts_utc")), "ts_utc"),
                "timestamp_obtained" => (
                    "run.timestamped",
                    s(&at(e, "details")["gen_time"]),
                    "details/gen_time",
                ),
                _ => continue,
            };
            let mut details = vec![("actor", s(at(e, "actor")).to_string())];
            if action == "timestamp_obtained" {
                details.push(("tsa", s(&at(e, "details")["tsa"]).to_string()));
                details.push(("covers_seq", at(e, "details")["covers_seq"].to_string()));
            }
            let f = Found {
                item: ItemRef::default(),
                kind,
                original: value.to_string(),
                file,
                file_sha256: &data.audit_sha256,
                pointer: format!("line:{line}/{pointer}"),
                details,
            };
            self.push(f, timefmt::rfc3339(value));
        }
        for it in data.items.values() {
            if let Some((line, m)) = &it.modified {
                let f = Found {
                    item: it.item_ref(""),
                    kind: "fs.modified",
                    original: m.clone(),
                    file,
                    file_sha256: &data.audit_sha256,
                    pointer: format!("line:{line}/details/modified_utc"),
                    details: vec![],
                };
                self.push(f, timefmt::rfc3339(m));
            }
        }
    }

    pub fn finish(mut self) -> ReadOutcome {
        self.out
            .events
            .sort_by(|a, b| (a.utc_s, a.utc_ns, &a.id).cmp(&(b.utc_s, b.utc_ns, &b.id)));
        self.out
    }
}

/// Convenience used by the engine: the reader for `tool`, if any.
pub fn reader_for<'a>(
    readers: &'a [Box<dyn SourceReader>],
    tool: &str,
) -> Option<&'a dyn SourceReader> {
    readers
        .iter()
        .find(|r| r.tool() == tool)
        .map(|r| r.as_ref())
}

/// Reads one verified run with the matching reader.
pub fn read_run(
    readers: &[Box<dyn SourceReader>],
    case_dir: &Path,
    run: &RunRef,
) -> Result<Vec<TimeEvent>, ReadError> {
    match reader_for(readers, &run.tool) {
        Some(r) if r.supports(&run.tool_version) => r.read(case_dir, run),
        Some(_) => Err(ReadError {
            reason: "unsupported_version".into(),
            detail: run.tool_version.clone(),
        }),
        None => Err(ReadError {
            reason: "unsupported_tool".into(),
            detail: run.tool.clone(),
        }),
    }
}

/// Index of an item report folder name `NNNNN-name`: the digits before the first `-` (at least five).
pub fn folder_index(folder: &str) -> Option<u64> {
    let (digits, _) = folder.split_once('-')?;
    if digits.len() < 5 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn folder_index_reads_every_digit() {
        assert_eq!(folder_index("00003-photo.jpg"), Some(3));
        assert_eq!(folder_index("99999-x"), Some(99_999));
        assert_eq!(folder_index("100000-x"), Some(100_000));
        assert_eq!(folder_index("1234567-a-b.pdf"), Some(1_234_567));
        assert_eq!(folder_index("0003-x"), None);
        assert_eq!(folder_index("00003x-y"), None);
        assert_eq!(folder_index("photo.jpg"), None);
    }

    use super::*;

    #[test]
    fn versions() {
        let r = all();
        let img = reader_for(&r, "rv-imgauth").unwrap();
        assert!(img.supports("0.3.0") && img.supports("0.3.1") && img.supports("0.3.12-rc.1"));
        assert!(img.supports("0.4.0"));
        assert!(
            !img.supports("0.6.0")
                && !img.supports("0.2.9")
                && !img.supports("0.3")
                && !img.supports("")
        );
        assert_eq!(r.len(), 7);
        for (tool, supported, next) in [
            ("rv-hashinv", "0.7.0", "0.8.0"),
            ("rv-rsmf", "0.6.0", "0.7.0"),
            ("rv-mailauth", "0.4.0", "0.5.0"),
            ("rv-avauth", "0.5.0", "0.6.0"),
            ("rv-pdfauth", "0.6.0", "0.7.0"),
            ("rv-imgauth", "0.5.0", "0.6.0"),
            ("rv-certcheck", "0.5.0", "0.6.0"),
        ] {
            let reader = reader_for(&r, tool).unwrap();
            assert!(reader.supports(supported), "{tool} {supported}");
            assert!(!reader.supports(next), "{tool} {next}");
        }
        // Runs that are not sources: skipped by the build (run.rs), never read.
        for t in ["rv-timeline", "rv-hub", "rv-report"] {
            assert!(reader_for(&r, t).is_none(), "{t}");
        }
    }

    /// A linked tool folder and a linked run folder are listed and refused, never followed.
    #[test]
    fn linked_run_folders_are_named_and_not_read() {
        let d = tempfile::tempdir().unwrap();
        let case = d.path().join("case");
        let far = d.path().join("elsewhere");
        std::fs::create_dir_all(far.join("R1").join("logs")).unwrap();
        std::fs::write(far.join("R1").join("logs").join("audit.jsonl"), "{}\n").unwrap();
        std::fs::create_dir_all(case.join("runs").join("rv-pdfauth")).unwrap();
        let text = serde_json::json!({"schema": CASE_SCHEMA}).to_string();
        std::fs::write(case.join("case.json"), text).unwrap();
        let link = crate::casepath::tests::link_dir;
        link(&far, &case.join("runs").join("rv-imgauth"));
        link(
            &far.join("R1"),
            &case.join("runs").join("rv-pdfauth").join("R1"),
        );
        let runs = discover_runs(&case).unwrap();
        let dirs: Vec<&str> = runs.iter().map(|r| r.run_dir.as_str()).collect();
        assert_eq!(dirs, ["runs/rv-imgauth", "runs/rv-pdfauth/R1"]);
        for r in &runs {
            let e = RunData::load(&case, r).err().unwrap();
            assert_eq!(e.reason, "unreadable", "{}", e.detail);
            assert!(e.detail.contains("is a link, not followed"), "{}", e.detail);
        }
    }

    #[test]
    fn a_log_of_another_run_is_told_apart() {
        let row = |tool: &str, run_id: &str| RunRef {
            tool: tool.into(),
            run_id: run_id.into(),
            ..Default::default()
        };
        let first = |v: Value| v.as_object().unwrap().clone();
        let log = first(serde_json::json!({"run_id": "R2", "details": {"tool": "rv-imgauth"}}));
        assert_eq!(other_run(&log, &row("rv-imgauth", "R2")), None);
        for (tool, id) in [("RV-Imgauth", "R2"), ("rv-imgauth", "r2"), ("rv-hub", "R2")] {
            let why = other_run(&log, &row(tool, id)).unwrap();
            assert!(why.contains("is of run \"R2\" of rv-imgauth"), "{why}");
        }
        let old = first(serde_json::json!({"run_id": "R2", "details": {}}));
        assert_eq!(other_run(&old, &row("rv-imgauth", "R2")), None);
        assert!(other_run(&Map::new(), &row("rv-imgauth", "R2")).is_some());
    }

    #[test]
    fn an_announcement_without_tool_or_run_id_is_refused() {
        let d = tempfile::tempdir().unwrap();
        for (tool, id) in [("rv-imgauth", ""), ("", "R2")] {
            let run = RunRef {
                tool: tool.into(),
                run_id: id.into(),
                run_dir: "runs/rv-imgauth/R2".into(),
                ..Default::default()
            };
            let why = refused(d.path(), &run).unwrap();
            assert!(format!("{why:?}").contains("names no tool or no run ID"));
        }
    }

    /// A folder announced under the name of another tool is refused, and the run it belongs to is still listed.
    #[test]
    fn a_folder_announced_for_another_tool_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let case = d.path();
        std::fs::create_dir_all(case.join("runs").join("rv-imgauth").join("R2").join("logs"))
            .unwrap();
        let text = serde_json::json!({"schema": CASE_SCHEMA}).to_string();
        std::fs::write(case.join("case.json"), text).unwrap();
        let line = |tool: &str| {
            serde_json::json!({"action": "run_started", "run_id": "R2",
                "details": {"tool": tool, "run_dir": "runs/rv-imgauth/R2"}})
            .to_string()
        };
        let log = ["rv-hub", "", "rv-imgauth", "rv-imgauth"]
            .map(line)
            .join("\n");
        std::fs::write(case.join("case-log.jsonl"), log).unwrap();
        let runs = discover_runs(case).unwrap();
        let seen: Vec<(&str, bool)> = runs
            .iter()
            .map(|r| (r.tool.as_str(), refused(case, r).is_some()))
            .collect();
        assert_eq!(seen, [("rv-hub", true), ("", true), ("rv-imgauth", false)]);
    }

    #[test]
    fn run_dirs_must_stay_in_runs() {
        assert!(safe_run_dir("runs/rv-imgauth/20261110T100000Z-ab12cd"));
        for bad in [
            "runs/../x/y",
            "/runs/a/b",
            "runs/a",
            "runs/a/b/c",
            "C:/runs/a/b",
            "runs\\a\\b",
            "logs/a/b",
        ] {
            assert!(!safe_run_dir(bad), "{bad}");
        }
    }

    #[test]
    fn events_of_an_item_that_differs_from_the_registry_say_so() {
        let mut items = BTreeMap::new();
        for (index, id, mismatch) in [(1, "E0001", true), (2, "E0002", false)] {
            items.insert(
                index,
                RunItem {
                    index,
                    path: format!("R:/evidence/{id}.jpg"),
                    evidence_id: id.into(),
                    case_mismatch: mismatch,
                    ..Default::default()
                },
            );
        }
        let data = RunData {
            run: RunRef::default(),
            dir: PathBuf::new(),
            root: PathBuf::new(),
            audit: vec![],
            audit_sha256: String::new(),
            digests: BTreeMap::new(),
            items,
            output_items: BTreeMap::new(),
            input_skipped: 0,
            input_skipped_paths: Vec::new(),
        };
        let mut em = Emitter::new(&data);
        for i in [1, 2] {
            em.push(
                Found {
                    item: data.items[&i].item_ref(""),
                    kind: "fs.modified",
                    original: "2026-01-01T00:00:00Z".into(),
                    file: "logs/audit.jsonl",
                    file_sha256: "",
                    pointer: "line:1".into(),
                    details: vec![],
                },
                timefmt::rfc3339("2026-01-01T00:00:00Z"),
            );
        }
        let o = em.finish();
        let by_id = |id: &str| o.events.iter().find(|e| e.item.evidence_id == id).unwrap();
        assert_eq!(by_id("E0001").details["registry_match"], "differs");
        assert!(!by_id("E0002").details.contains_key("registry_match"));
    }

    #[test]
    fn recorded_outputs_must_stay_in_the_run_folder() {
        assert!(safe_rel("reports/items/00001-a.jpg/technical.json"));
        for bad in [
            "",
            "../x.json",
            "reports/../../x.json",
            "reports//x.json",
            "reports/./x.json",
            "/etc/passwd",
            "C:/Windows/win.ini",
            "reports/..\\..\\x.json",
            "rsmf/\\\\server\\share\\x",
            "reports/x.json:stream",
        ] {
            assert!(!safe_rel(bad), "{bad}");
        }
        let e = Map::from_iter([
            ("action".to_string(), Value::from("output_written")),
            (
                "details".to_string(),
                serde_json::json!({"file": "..\\..\\..\\outside\\x.json", "sha256": "00"}),
            ),
        ]);
        assert!(recorded_outputs(&e).is_empty());
    }
}
