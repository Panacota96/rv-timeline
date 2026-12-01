<!--
Title: a Conventional Commit, for example `fix(core): reject truncated input` or `docs: add the FR quick guide`.
release-please builds the changelog and the version from it (`feat:` minor, `fix:` patch, `!` breaking).
-->

## Summary

<!-- What changed and why. Keep it short; reviewers read the diff for the how. -->

## Roadmap item / issue

<!-- For example "R-000" and/or "Closes #0". Write "none" if there is neither. -->

## Tests

<!-- What you ran and the result (counts), and any new test that fails without this change. -->

## Checklist

- [ ] The PR title is a Conventional Commit (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:` ...).
- [ ] Checks pass locally:
      Rust: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
      `cargo test --workspace --locked`;
      Python: `ruff format --check`, `ruff check`, `pytest`.
- [ ] `cargo deny check` passes (Python: `pip-audit` over the lock file). No GPL, AGPL or LGPL dependency was added.
- [ ] Shared byte-identical files are untouched, or every copy changed in the same change set with its SHA-256 in
      this PR: `src/core/src/trust.rs`, `time.rs`, `outputs.rs`, `hash.rs`, `audit.rs`, `update.rs`; the AppId table
      in `src/cli/tests/packaging.rs`; `deny.toml`; `tests/verify_chain.py`; `.github/ISSUE_TEMPLATE/*` and
      `.github/pull_request_template.md`.
- [ ] Docs updated in English, Spanish and French, and `python -I scripts/check_doc_parity.py` passes (if present).
- [ ] `docs/usage-cli.md` regenerated with `<tool> docs-cli` if any `--help` text changed.
- [ ] Evidence is never modified: no code path opens evidence for writing or writes outside the output folder.
- [ ] No secrets, private keys, passwords, PINs or tokens, and no real personal or case data, in code, samples,
      tests, fixtures or logs. Samples are synthetic.
- [ ] "To be verified" markers in LICENSE, COMMERCIAL.md, `docs/admissibility.md` and the compliance matrices are
      kept; legal drafts are not presented as final legal advice.
- [ ] Wording reports signals, not verdicts: every finding says what it shows and what it does not prove, in all
      three languages.
