//! `timestamp` on a log folder that is a link, from outside and from inside that folder.

#![cfg(windows)]

use std::path::Path;
use std::process::Command;

#[test]
fn timestamp_refuses_a_linked_log_folder_also_from_inside() {
    let d = tempfile::tempdir().unwrap();
    let run = d
        .path()
        .join("case")
        .join("runs")
        .join("rv-timeline")
        .join("R1");
    let target = d.path().join("elsewhere");
    let mut log = rv_timeline_core::audit::AuditLog::create(&target, "R1", "tester").unwrap();
    log.record("run_started", None, serde_json::json!({}))
        .unwrap();
    drop(log);
    std::fs::create_dir_all(&run).unwrap();
    let logs = run.join("logs");
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&logs)
        .arg(&target)
        .output()
        .unwrap();
    assert!(made.status.success());
    let before = std::fs::read(target.join("audit.jsonl")).unwrap();
    let stamp = |cwd: &Path, log: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_rv-timeline"))
            .current_dir(cwd)
            .args(["timestamp", log, "--tsa-url", "http://127.0.0.1:9/"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(!out.status.success(), "{log}: {said}");
        assert!(said.contains("is a link"), "{log}: {said}");
    };
    // The folder that a shell keeps after `cd` into a link is the link.
    for log in ["audit.jsonl", ".", ".\\audit.jsonl", "..\\logs"] {
        stamp(&logs, log);
    }
    stamp(&run, "logs");
    stamp(&run, "logs\\");
    assert_eq!(std::fs::read(target.join("audit.jsonl")).unwrap(), before);
    assert_eq!(std::fs::read_dir(&target).unwrap().count(), 2);
}
