//! The sample case in `tests/contracts/case` was written by three different Rakvor tools. Every Rakvor tool
//! has the same copy and reads it with its own code (docs/contracts.md): a change that would break another tool fails
//! here first. Shared file: only the crate name differs between the repositories.

use rv_timeline_core::case::{verify_case, verify_log_and_registry};
use rv_timeline_core::hash::{HashAlgo, hash_bytes};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contracts")
}

/// Every file under `dir`, by its path with forward slashes.
fn files(dir: &Path) -> BTreeMap<String, PathBuf> {
    let (mut out, mut todo) = (BTreeMap::new(), vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display())) {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let rel = p.strip_prefix(dir).unwrap().to_string_lossy();
                out.insert(rel.replace('\\', "/"), p.clone());
            }
        }
    }
    out
}

/// A copy to work on: the sample itself is never written to.
fn copy_of_the_case(to: &Path) -> PathBuf {
    let case = to.join("case");
    for (rel, from) in files(&contracts().join("case")) {
        let p = case.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::copy(from, p).unwrap();
    }
    case
}

#[test]
fn the_samples_are_the_same_in_every_tool() {
    let list = std::fs::read_to_string(contracts().join("files.sha256")).unwrap();
    let expected: BTreeMap<String, String> = list
        .lines()
        .map(|l| l.split_once("  ").expect("<sha256>  <path>"))
        .map(|(h, p)| (p.to_string(), h.to_string()))
        .collect();
    let mut root = contracts();
    let mut found: BTreeMap<String, String> = files(&root)
        .into_iter()
        .filter(|(rel, _)| rel != "files.sha256")
        .map(|(rel, p)| {
            (
                rel,
                hash_bytes(&std::fs::read(p).unwrap(), HashAlgo::Sha256),
            )
        })
        .collect();
    // The page that explains them.
    root.pop();
    root.pop();
    let page = std::fs::read(root.join("docs/contracts.md")).unwrap();
    found.insert(
        "docs/contracts.md".into(),
        hash_bytes(&page, HashAlgo::Sha256),
    );
    assert_eq!(
        found, expected,
        "change the contracts in rakvor-tool-forge and copy them to every tool"
    );
}

#[test]
fn a_case_written_by_other_tools_verifies() {
    let d = tempfile::tempdir().unwrap();
    let v = verify_case(&copy_of_the_case(d.path()));
    assert_eq!(v.problems, Vec::<String>::new());
    assert_eq!(
        (v.case_id.as_str(), v.registry_items, v.runs),
        ("SAMPLE-1", 1, 3)
    );
    assert!(v.outputs_recorded > 0 && v.outputs_verified == v.outputs_recorded);
}

#[test]
fn an_altered_copy_is_reported() {
    let d = tempfile::tempdir().unwrap();
    let case = copy_of_the_case(d.path());
    let all = files(&case);
    let one = |part: &str| {
        all.iter()
            .find(|(rel, _)| rel.contains(part))
            .unwrap_or_else(|| panic!("no {part} in the sample"))
            .1
    };
    for (what, from, to) in [
        ("case.json", "SAMPLE-1", "SAMPLE-2"),
        ("case-log.jsonl", "Sample examiner", "Another examiner"),
        ("evidence/registry.json", "message.eml", "massage.eml"),
        ("logs/audit.jsonl", "Sample examiner", "Another examiner"),
        ("reports/statistics.json", "SAMPLE-1", "SAMPLE-2"),
        ("technical.json", "message.eml", "massage.eml"),
    ] {
        let path = one(what);
        let text = std::fs::read_to_string(path).unwrap();
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text, "{what} does not contain {from}");
        std::fs::write(path, changed).unwrap();
        assert!(!verify_case(&case).problems.is_empty(), "{what}");
        std::fs::write(path, text).unwrap();
    }
    assert!(verify_case(&case).problems.is_empty());
}

#[test]
fn every_file_names_a_format_of_the_page() {
    let page = std::fs::read_to_string(contracts().join("../../docs/contracts.md")).unwrap();
    let mut seen = 0;
    for (rel, p) in files(&contracts().join("case")) {
        if !rel.ends_with(".json") || rel.ends_with("environment.json") {
            continue;
        }
        let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        let schema = v["schema"].as_str().unwrap_or_default();
        assert!(!schema.is_empty(), "{rel} names no format");
        assert!(
            page.contains(&format!("`{schema}`")),
            "{rel}: {schema:?} is not on the page"
        );
        seen += 1;
    }
    assert!(seen >= 8, "only {seen} JSON files checked");
}

/// A case of a later format is refused with its name, not read as if it were known.
#[test]
fn an_unknown_case_format_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let case = copy_of_the_case(d.path());
    let p = case.join("case.json");
    let text = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, text.replacen("rakvor.case/1", "rakvor.case/2", 1)).unwrap();
    assert!(!verify_case(&case).problems.is_empty());
    assert!(verify_log_and_registry(&case).is_err());
}
