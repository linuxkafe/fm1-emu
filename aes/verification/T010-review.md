# T010 — Critical review (retroactive audit, 2026-12-26)

Implemented: `updater.rs` (redirect-tag trick, numeric semver, arch asset, ELF magic, `.prev` backup, atomic rename), background thread + mpsc, `--check-update`, `--update-now`, `--no-auto-update`, headless guard.

Defect found during T011 audit: `--update-now` was gated by `updater::check()` (no-op at current version) and re-executed itself with `--update-now` (loop). Fixed in T011 and covered by `self_update_e2e.rs`.

Verdict: **APPROVED WITH CONDITION** — first real newer-tag update on Deck remains untested until a release above v0.7.0 is published.
