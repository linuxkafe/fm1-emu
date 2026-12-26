# T011 — Verify

Command: `FM1_GIT=T011-audit-20261226 FM1_GIT_DATE=... cargo test -p fm1-live`
- unit: 81 passed, 0 failed
- remote_e2e: 4 passed, 0 failed
- self_update_e2e (local HTTP, hermetic): 2 passed, 0 failed
  - `check_and_update_now_swap_the_binary_and_keep_a_backup`
  - `update_now_forces_a_repull_even_below_the_running_version`

`cargo clippy -p fm1-live --all-targets`: 0 errors (pre-existing warnings only: unused `i`, unused `mut theme`, unused assignment to `base` at init).

`cargo build --release -p fm1-live`: OK, `fm1-live 0.7.0 (T011-audit-20261226, 2026-12-26T14:03:57+00:00)`.
`./target/release/fm1-live --check-update`: `up to date` (exit 0).
`./target/release/fm1-live --pad-probe`: prints `no /dev/input/js0 or js1 found` on host (expected).

**Not verified:** on-device Deck install, R3 button number, and on-screen theme switch — Deck unreachable (`ssh deck@steamdeck`: `No route to host`). Report as BLOCKED, not PASS.
