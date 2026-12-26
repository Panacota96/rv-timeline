# Contracts between the Rakvor tools

The Rakvor tools never call each other's code. They work together through files in a case folder, a few command-line
calls and exit codes. This page is the one list of those formats: who writes each, who reads it and what a reader
does when it does not know what it finds.

The page and the sample case in `tests/contracts/` are the same in every Rakvor repository. The test
`contracts` in each tool reads the samples with that tool's own code, so a change that breaks another tool fails
there first. The change is made in the template (rakvor-tool-forge) and copied to every tool.

## The way of a case

```mermaid
flowchart LR
    T["RV Triage<br/>collects"] -->|package + manifest.json| H["RV HashInv<br/>registers"]
    H -->|registry.json| A["Analysis tools<br/>PDFAuth, ImgAuth, MailAuth,<br/>AvAuth, RSMF, CertCheck"]
    A -->|technical.json, statistics.json| L["RV Timeline<br/>orders events"]
    A --> R["RV Report<br/>drafts the expert report"]
    L -->|statistics.json, timeline.jsonl| R
    U["RV Hub<br/>opens and verifies"] -->|describe, verify-log| H
    U --> A
    U --> L
    U --> R
```

Every arrow that ends in a run also adds entries to the case log, and every tool can verify the whole case.

## Files in a case folder

| File | Format | Written by | Read by |
| --- | --- | --- | --- |
| `case.json` | `rakvor.case/1` | The first tool given a new case folder, once | All tools |
| `case-log.jsonl` | Audit entries, chained | Every tool that works on the case, RV Hub included | All tools |
| `evidence/registry.json` | `rakvor.registry/1` | RV HashInv only | Analysis tools, RV Timeline (registration dates), RV Report, RV Hub |
| `evidence/registry.csv` | Table for people | RV HashInv only | Nobody: `verify-case` compares it with the JSON |
| `runs/<tool>/<RUN-ID>/logs/audit.jsonl` | `rakvor.audit/1` | The tool, during its run | `verify-log`, `verify-case`, RV Hub, RV Timeline, RV Report |
| `runs/…/logs/review.jsonl` | `rakvor.review/1` | The window, when results are viewed | `verify-log`, `verify-case`, RV Hub |
| `runs/…/reports/statistics.json` | `rakvor.statistics/1` | Every tool | RV Report; from RV Timeline also its `timeline` part |
| `runs/…/reports/items/*/technical.json` | `rakvor.item-technical/1` | Every tool that examines items | RV Timeline, RV Report |
| `runs/…/reports/items/*/summary.json`, `custody.json` | `rakvor.item-summary/1`, `rakvor.item-custody/1` | Every tool that examines items | People |
| `runs/rv-timeline/…/reports/timeline.jsonl` | One event per line, no format name | RV Timeline | RV Report names the file and its hash; other timeline programs |
| `runs/rv-report/…/reports/expert-report.json` | `rakvor.expert-report/1` | RV Report | People, scripts |

Files of one tool that RV Timeline reads for their dates (all are in `runs/…/reports/items/*/` unless a folder is given):

| File | Format | Written by |
| --- | --- | --- |
| `metadata.json` | No format name | RV ImgAuth, RV AvAuth |
| `headers.json` | `rv-mailauth.headers/1` | RV MailAuth |
| `mbox_index.json` | `rv-mailauth.mbox-index/1` | RV MailAuth, for a mailbox |
| `chain.json` | `rakvor.cert-chain/1` | RV CertCheck |
| `runs/…/rsmf/trace.json`, `runs/…/rsmf/conversions.json` | No format name | RV RSMF |

A file without a format name is known by the version of the tool that wrote it: RV Timeline reads only the versions
in its list. RV MailAuth also writes `dkim.json` (`rv-mailauth.dkim/1`), which no other tool reads.

The layout, the events and the locking are in [case-folder.md](case-folder.md); the entry format and the hash chain in
[forensic-audit.md](forensic-audit.md).

## Outside a case folder

| What | Format | Written by | Read by |
| --- | --- | --- | --- |
| `manifest.json` of a collection | `rakvor.triage-manifest/1` | RV Triage | RV HashInv |
| Answer of `<tool> describe --json` | `rakvor.describe/1` | Every tool | RV Hub |
| Answer of `<tool> update-check --json` | `rakvor.update-check/1` | Every tool | Scripts |
| Lines of `--progress jsonl` | One JSON event per line, no format name | Every tool | Tools that start RV HashInv themselves (`--intake hashinv`), scripts |

## Exit codes

| Code | Meaning | What a caller may conclude |
| :-: | --- | --- |
| 0 | Finished, nothing serious found; or the verification passed | The run is complete |
| 1 | It could not run (file missing, output not writable, case locked) | No result |
| 2 | Wrong use (unknown option, case of another ID or format) | No result |
| 3 | Finished with something to review; or the case or log did not verify | Read the output: a finding and a broken case share this code |
| 130 | Cancelled | Partial output, recorded as cancelled |

Which finding gives 3 depends on the tool: a high one in the tools that examine evidence; a medium one or an excluded
run is enough in RV Timeline and RV Report. `<tool> describe --json` lists the exact meaning under `exit_codes`.

## Rules for a writer

1. A new JSON file names its format in `schema` (the manifest of a collection: `format`). The older files marked
   "no format name" above change only together with the list of versions in RV Timeline.
2. A new optional field keeps the number. A field that is removed, renamed or changes meaning needs the next number
   (`/2`) and a reader that still knows the old one.
3. A file that others rely on is recorded with its hash in the audit log of the run that wrote it.
4. The case log is only extended when the case verifies.

## Rules for a reader

1. Check the format name before the content. An unknown format is **said**, with the file and the format found. It is
   never read as if it were known, and never skipped in silence.
2. Nothing is shown as 0 or as empty because it could not be read: "could not be read" and "none" are different
   results.
3. Read only runs that verify: chain, recorded end, recorded files and the entry in the case log. A run that is left
   out is listed with the reason.
4. Unknown extra fields are ignored; unknown events in a progress stream too.
5. A version of another tool that a reader does not know is left out with its version in the message, not guessed.

Tools that do not follow a rule yet say so in their release notes when they change; the state of each is tracked in
the project's roadmap.

## The samples

```mermaid
flowchart LR
    S["tests/contracts/case<br/>one small case written by the tools"] --> C{"contracts test<br/>in every tool"}
    F["files.sha256"] --> C
    C -->|"verifies with this tool's code"| OK["passes"]
    C -->|"altered copy"| X["must be reported"]
```

`tests/contracts/case` is a small case with invented evidence: an intake, an analysis and a timeline. Its files must
keep their exact bytes, so `.gitattributes` turns off line-ending changes there. `files.sha256` lists every file of
the folder: a copy that differs between repositories fails the test.
