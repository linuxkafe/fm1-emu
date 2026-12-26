# T010 — Verify (retroactive audit, 2026-12-26)

- `crates/fm1-live/src/updater.rs` unit tests: tag parsing, semver compare, arch asset URL — pass.
- `crates/fm1-live/tests/self_update_e2e.rs` (added in T011): 2 hermetic local-HTTP tests pass, proving `--check-update` (exit 0/2), `apply()` ELF check, atomic swap, `.prev` backup, and `--update-now` forced re-pull. This closes the previously missing T010 e2e acceptance criterion.
- On Deck (2026-12-24, T010 build): `~/bin/fm1-live --check-update` → `up to date` (exit 0); desktop launch clean with `gamepad: opened /dev/input/js0`.
- Real newer-tag auto-update on Deck not yet exercised (release tag v0.7.0 equals `CARGO_PKG_VERSION`); rollback path `<exe>.prev` is in place.
