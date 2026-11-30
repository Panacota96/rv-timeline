# Quick guide

RV Timeline builds one timeline of a Rakvor case folder from the runs of the other Rakvor tools (rv-hashinv,
rv-pdfauth, rv-imgauth, rv-rsmf, rv-mailauth, rv-certcheck, rv-avauth). It never opens the evidence: it verifies
every tool run first (audit chain intact, run finished, every output it reads still has the digest of the run's own
audit log), reads the time values of each verified run in UTC with the source's original wording and a citation
(run, output file, its SHA-256, place in the file), orders them, and writes `timeline.jsonl` for Timesketch, a report
per evidence item and a statistics report, inside the case folder. Where sources disagree in time it reports
**signals, not verdicts**: each one says what it shows and what it does not prove. A timeline without signals does
not prove that the times are true, and a signal does not show who changed what; clocks can be wrong. A run that
fails verification is excluded, never partly read. This page covers the five common tasks. The full guide is
[usage.md](usage.md), and every option is in [usage-cli.md](usage-cli.md).

```mermaid
flowchart LR
    C[("Case folder<br/>runs of the other tools")] --> B["1 · build"]
    C --> N["2 · build --tool / --from / --to"]
    B --> R[("runs/rv-timeline/RUN-ID<br/>logs + reports + timeline.jsonl")]
    N --> R
    R --> VL["3 · verify-log"]
    C --> VC["4 · verify-case"]
    R -. "offline build" .-> TS["5 · timestamp"]
    TS --> VL
    R --> K[/"Timesketch import"/]
```

## Two ways to use it

| Mode | Program | When to use it |
| --- | --- | --- |
| Desktop app (GUI) | `rv-timeline-gui.exe` (Start menu: *RV Timeline*) | Windows 10/11. You choose the case folder and the settings, press **Build the timeline**, then **Open the timeline view** to browse the events and the signals. |
| Command line (CLI) | `rv-timeline.exe` | Scripts, batches and the verification commands (`verify-log`, `verify-case`, `timestamp`). |

Both use the same engine. With the same case and settings they write the same `timeline.jsonl` (same SHA-256) and the
same signals.

## Desktop app: what each button does

Nothing is written to disk until you press **Build the timeline**. Each change you make before that is kept in
memory, then written to the build's audit log as a `ui_*` entry when the build starts. What you do in the timeline
view after the build is written to the build's review log (`review.jsonl`).

| Button or box | What it does | What it writes |
| --- | --- | --- |
| **Browse…** next to **Case folder** (or drag the folder onto the window) | Chooses the case folder. It is opened and verified at once; the line below shows the case id, the registered items and the output folder `<case>/runs/rv-timeline/<RUN-ID>`. | `ui_case_dir_changed` |
| **Open the latest timeline of this case** | Opens the most recent finished build of this case without building again. | Nothing until the view is opened |
| **Display zone** | UTC (default), America/Bogota, Europe/Paris, or a typed fixed offset such as `-05:00`. Only adds a local-time column: events are always ordered by UTC. | `ui_display_zone_changed` |
| Tool tick boxes (**Tools read**) | One tick per tool (rv-hashinv … rv-avauth); at least one stays ticked. | `ui_tools_filter_changed` |
| **From (UTC)** and **To (UTC)** (text fields) | Only events in that window (`YYYY-MM-DD [HH:MM:SS]`). | `ui_window_changed` |
| **Clock skew tolerated (s)** and **Maximum events** (text fields) | The tolerance before two sources' order becomes a signal (default 300 s) and the cap on events (default 5000000). | `ui_clock_skew_changed`, `ui_max_events_changed` |
| **Write timeline.jsonl (Timesketch import)** | On by default. Writes the Timesketch file (and lets the timeline view list the events). | `ui_timesketch_changed` |
| **Report language** and **Examiner** | English, Español, Français, or all three; the examiner's name (default: your Windows user). | `ui_language_changed`; the examiner goes into every audit entry and report |
| **Custody form** | Shown, not editable: the case folder's jurisdiction applies. | Nothing |
| **Trusted timestamp** (tick box and address) | On by default. Asks the RFC 3161 authority at that address to timestamp the audit log. | `ui_timestamp_changed` |
| **Browse…** next to **Signing certificate (.p12/.pfx)** | Chooses your certificate. Each PDF report is then signed with it. Type the **Certificate password** in the field below it. The password is kept in memory only and is never logged. | `ui_signing_certificate_changed` (the path only) |
| **Build the timeline** | Starts the build with the settings shown. | `ui_start_clicked`, then the whole build (see [Where the outputs go](#where-the-outputs-go)) |
| **Cancel** | Stops after the current run and writes partial reports. | `run_cancelled` |
| **Open report** | Opens the statistics report (`statistics.<LANG>.html`) of the finished build. | Nothing |
| **Open log folder** | Opens the build's log folder. | Nothing |
| **Open the timeline view** | Opens the viewer, after checking `statistics.json` and `timeline.jsonl` against the digests in the audit log (shown only when they match). | `ui_timeline_viewed` (or `ui_timeline_refused`) in `review.jsonl` |
| **Back** | Leaves the timeline view. | Nothing |
| **UTC** / the build's display zone (next to *Times first in*) | Which time comes first in the event list. | `ui_timeline_zone_toggled` in `review.jsonl` |
| **All** and the values of the **Tool**, **Evidence item**, **Kind** and **Severity** filters | Shows only the matching events; **All** removes that filter. | `ui_timeline_filter_changed` in `review.jsonl` |
| **Apply** and **Clear filters** | Applies the From / To window typed in the viewer, or removes every filter. | `ui_timeline_filter_changed` in `review.jsonl` |
| A signal (left panel) and an event (list) | Selecting a signal highlights its events; selecting an event shows its details and citation below. | `ui_signal_selected`, `ui_event_viewed` in `review.jsonl` |
| **x** (event details) | Closes the event details. | Nothing |

The timestamp is eIDAS-qualified only if the TSA address is that of a qualified trust service provider (QTSP) on an EU
trusted list; the default address (DigiCert) is not one.

The **Interface language** selector (top right) is recorded as `ui_interface_language_changed`. When RV Hub opens the
app on a case folder, the log starts with `ui_case_dir_from_launcher`.

## Task 1: Build the timeline of a case

1. Check the build once on this PC: `rv-timeline self-test` must print `PASS` for every algorithm (exit code 0).
2. Make sure the case is complete: rv-hashinv registered the evidence and every analysis tool finished its run in the
   case folder (a run that did not finish is excluded).
3. Build the timeline. Leave out `--no-timestamp` when the PC can reach the TSA: the build then also obtains the
   timestamp (`timestamp: ok …`).

   ```powershell
   rv-timeline build --case-dir case --display-zone America/Bogota --lang es --actor "Ana Ruiz" --no-timestamp
   ```

4. Read the summary. On a copy of the sample case (`examples\sample\case`, written by six Rakvor tools on synthetic
   evidence) in `case`, offline (`--no-timestamp`), the command above prints:

   ```text
   DONE (to review: excluded runs or medium/high signals)  run 20261127T100700Z-db4b06
     case:     RV-SAMPLE-001
     runs:     verified 7, excluded 0, skipped 0
     events:   154 (zone unknown: 5)  items: 21  elapsed: 1.5 s
     signals:  high 1, medium 5, low 1, info 1
     timeline: case\runs\rv-timeline\20261127T100700Z-db4b06\reports\timeline.jsonl
     timestamp: off
     report:   case\runs\rv-timeline\20261127T100700Z-db4b06\reports\statistics.es.html
     logs:     case\runs\rv-timeline\20261127T100700Z-db4b06\logs
   ```

5. Open the `report:` file: the runs considered (with the reason of any excluded run), the signals, then each item's
   events. Import `timeline.jsonl` into Timesketch, or open it in the desktop app (**Open the timeline view**).

**What it writes:** only inside the case folder: `runs/rv-timeline/<RUN-ID>/logs/` (audit log, `hashes.csv` of every
case file read, `environment.json`), `runs/rv-timeline/<RUN-ID>/reports/` (`timeline.jsonl`, statistics report, and
per item a technical review, a summary and a custody form), and the build's `run_started` and `run_finished` entries
in `case-log.jsonl`. The evidence and the other tools' runs are only read.

**How to read the result:** `DONE` with exit code 0 means that every run was verified and no medium- or
high-severity signal was raised. `DONE (to review: …)` with exit code 3 is a normal outcome, not an error: a run was
excluded (`excluded` above 0, the reason is listed), or a signal needs review (the sample plants some). Each signal
states what it shows and what it does not prove; [usage.md](usage.md#4-interpreting-each-signal) says what to check
first. `zone unknown` counts the events whose source had no time zone: they are placed as if UTC, never converted.
Exit code 3 before anything is read means that the case folder failed verification: nothing was written to it.

Build options:

| Option | What it sets |
| --- | --- |
| `--case-dir` | The case folder (the one that holds `case.json`). Required. |
| `--case` (`-c`) | The case id: when given, it must match `case.json`. |
| `--display-zone` | UTC (default), a fixed offset (`-05:00`), America/Bogota or Europe/Paris: adds a local-time column. |
| `--lang` (`-l`) | Report language(s): en, es, fr (comma-separated) or all. |
| `--actor` (`-a`) | Examiner name in the audit log and the reports. |
| `--hash` (`-H`) | One or two of md5, sha1, sha256, sha512, sha3-256, blake3 for the files the build writes (default sha256). |
| `--progress` (`-p`) | bar, jsonl (one JSON event per line) or none. |
| `--jurisdiction` (`-j`) | Recorded as requested; the case's own jurisdiction (co or fr) sets the custody form. |
| `--out` (`-o`) | Accepted and ignored: every output goes inside the case folder. |
| `--tsa-url` | RFC 3161 authority (default `http://timestamp.digicert.com`). |
| `--no-timestamp` | No timestamp request (offline labs). |
| `--sign-cert` | Your `.p12`/`.pfx` certificate: each PDF report is signed with it. |
| `--sign-pass-env` | The environment variable that holds its password (default `RV_SIGN_PASSWORD`). |
| `--tool`, `--from`, `--to`, `--clock-skew`, `--max-events`, `--no-timesketch` | Narrow the build (Task 2). |

## Task 2: Narrow the timeline

1. Choose what to keep: some tools only (`--tool`), a UTC window (`--from` and `--to`, RFC 3339), another clock-skew
   tolerance (`--clock-skew`, seconds), a cap on events (`--max-events`), or no Timesketch file (`--no-timesketch`).
2. Build with those options, for example only mail and images in November 2026:

   ```powershell
   rv-timeline build --case-dir case --tool rv-mailauth,rv-imgauth --from 2026-11-01T00:00:00Z --to 2026-11-30T00:00:00Z --clock-skew 120 --max-events 100000 --no-timestamp
   ```

3. Read the summary: the other runs are listed as skipped, never silently left out:

   ```text
   DONE (to review: excluded runs or medium/high signals)  run 20261127T100712Z-ecc6cb
     case:     RV-SAMPLE-001
     runs:     verified 2, excluded 0, skipped 6
     events:   29 (zone unknown: 3)  items: 21  elapsed: 1.2 s
     signals:  high 0, medium 2, low 1, info 1
     timeline: case\runs\rv-timeline\20261127T100712Z-ecc6cb\reports\timeline.jsonl
     timestamp: off
     report:   case\runs\rv-timeline\20261127T100712Z-ecc6cb\reports\statistics.en.html
     logs:     case\runs\rv-timeline\20261127T100712Z-ecc6cb\logs
   ```

**What it writes:** a new build under `runs/rv-timeline/<RUN-ID>/`, as in Task 1; what was left out (runs skipped,
events outside the window, a cap reached) is in its audit log and its reports.

**How to read the result:** signals are computed over the events kept: a window that leaves out an item's intake also
removes its intake signals. For a court report, build once over the whole case (Task 1) and narrow in the timeline
view or in Timesketch; keep any narrowed build with its options. Exit code 2 means a usage error: an unknown tool or
display zone, `--from`/`--to` not RFC 3339 or reversed, or `--max-events 0`.

## Task 3: Verify a build's audit log

1. Point `verify-log` at the build's log folder (or at the `audit.jsonl` in it):

   ```powershell
   rv-timeline verify-log case\runs\rv-timeline\20261127T100700Z-db4b06\logs
   ```

2. Read the output:

   ```text
   OK  67 entries, chain intact: case\runs\rv-timeline\20261127T100700Z-db4b06\logs\audit.jsonl
       truncation: the final entry #67 is anchored by the case log (run_finished)
       review log: none
       outputs: 237 verified of 237 recorded (sha256)
   ```

3. If the build has a timestamp, add `--tsa-ca <TSA roots.pem>` to also check the TSA certificate chain against the
   TSA's own root certificates.

**What it writes:** nothing. It only reads.

**How to read the result:** `OK` (exit code 0) means that no entry was edited, deleted or re-ordered, that the log
still ends with the entry the case log recorded (`truncation` line), that each timestamp token matches, that the
review log (viewing in the GUI) is intact, and that `timeline.jsonl`, every report, `hashes.csv` and `environment.json`
still have the digests the log recorded. `BROKEN` (exit code 3) lists one problem per line. Exit code 1 means that the
log or the `--tsa-ca` file cannot be read. Revocation of the TSA certificate is never checked.

## Task 4: Verify the whole case

1. Run `verify-case` on the case folder; add `--rehash` where the registered evidence is reachable (it reads every
   item again):

   ```powershell
   rv-timeline verify-case case
   ```

2. Read the output (after Tasks 1 and 2: the seven tool runs of the sample and the two builds):

   ```text
   OK  case RV-SAMPLE-001: 21 case-log entries, 21 registered items, 9 runs verified: case
       review logs: 0 entries across the runs, all verified
       outputs: 1081 verified of 1081 recorded by the runs' audit logs
   ```

**What it writes:** nothing. It only reads.

**How to read the result:** `OK` (exit code 0) means that the case log, the registry, every run's audit log and review
log (of every Rakvor tool) and every recorded output are intact. Warnings (for example a run still in progress, or an
item not reachable for `--rehash`) are printed but do not fail the check. `BROKEN` (exit code 3) lists each failed
check. Exit code 1 means that the folder is not a case folder (no `case.json`).

## Task 5: Add the timestamp after offline work

1. Offline, build as usual, or with `--no-timestamp` (or `RV_NO_TIMESTAMP=1`) so that no request is sent. Without
   `--no-timestamp`, the summary shows `timestamp: pending`.

   ```powershell
   rv-timeline build --case-dir case --no-timestamp
   ```

2. Once the network is back, timestamp the build's log folder:

   ```powershell
   rv-timeline timestamp case\runs\rv-timeline\20261127T100728Z-0a302a\logs
   ```

3. Read the result: `OK  timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69`. Use
   `--tsa-url` to choose another authority, and `--actor` to name the examiner in the new audit entry.
4. Run Task 3 on the same folder. It now shows the timestamp line and `TSA signature valid`:

   ```text
   OK  70 entries, chain intact: case\runs\rv-timeline\20261127T100728Z-0a302a\logs\audit.jsonl
       timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #69 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       review log: none
       outputs: 237 verified of 238 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00069.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**What it writes:** `timestamp-<SEQ>.tsr` (the RFC 3161 token) and `timestamp-<SEQ>.json` in the log folder, and
the `timestamp_obtained` entry in `audit.jsonl`.

**How to read the result:** exit code 0 means that the timestamp was obtained and logged. Exit code 1 means that the
authority could not be reached; nothing changed, so try again later. Exit code 3 means that the log is missing or
broken; no timestamp is added to a broken log. The timestamp proves when the log existed, not that the times in the
timeline are true.

## Other commands

| Command | What it does |
| --- | --- |
| `rv-timeline self-test` | Checks every hash algorithm against published test values. |
| `rv-timeline update-check` | Tells you whether a newer release is published. It only notifies: nothing is downloaded. `RV_NO_UPDATE_CHECK=1` turns it off. |
| `rv-timeline describe --json` | Prints the tool's description for RV Hub. It reads and writes nothing. |

## Exit codes

| Code | Meaning | Returned by |
| --- | --- | --- |
| 0 | `build`: every run verified and no medium- or high-severity signal; verification commands: everything checked is intact. | every command |
| 1 | Runtime error: case log locked by another tool, output not writable, signing certificate unreadable, TSA unreachable (`timestamp` only; `build` shows `timestamp: pending` and goes on), not a case folder (`verify-case`), a failed self-test, or an update check that could not be made. | `build`, `verify-log`, `verify-case`, `timestamp`, `self-test`, `update-check` |
| 2 | Usage error: unknown option, tool or display zone, more than two algorithms, `--from`/`--to` not RFC 3339 or reversed, `--max-events 0`, a folder that is not a case folder, `--case` of another case. | every command (unknown option); `build` |
| 3 | `build`: at least one run excluded or one medium- or high-severity signal, or the case folder fails verification (nothing written); a broken log, a failed case check, or (for `update-check`) a newer release. | `build`, `verify-log`, `verify-case`, `timestamp`, `update-check` |
| 130 | Cancelled with Ctrl+C: partial reports are written and the cancellation is in the audit log. | `build` |

## Where the outputs go

```mermaid
flowchart TB
    CASE["--case-dir CASE"] --> RUN["runs/rv-timeline/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-SEQ.tsr/.json · review.jsonl"]
    RUN --> R["reports/<br/>timeline.jsonl · statistics.json/.LANG.html/.LANG.pdf"]
    R --> I["items/NNNNN-name/<br/>technical · summary · custody"]
    CASE --> CJ["case-log.jsonl<br/>run_started · run_finished"]
    CASE -. "read only" .-> O["runs/&lt;other tools&gt;/ · evidence/"]
```

Every output goes inside the case folder, under `<CASE>/runs/rv-timeline/<RUN-ID>/`; `--out` is accepted and
ignored. Keep the whole case folder: the build's log folder is the proof of what was read and done.
