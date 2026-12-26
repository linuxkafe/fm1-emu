# T011 — Critical review

**Simplicity:** `build_fw_menu()` removes duplicated menu construction; `needs_firmware_update()` is 6 lines, pure and tested; no new dependencies.

**Correctness:**
- Menu ids cross-checked against `gamepad.rs`: btn 0→12, 1→13, 2→9, 3→8, 8→Firmware(-1), 9→Menu, 10→fine toggle, 11→NextTheme.
- `close_menu` flag avoids borrow conflict while `fw_menu` is mutably borrowed.
- `--update-now` no longer calls `check()` (which gated on `is_newer`) and no longer re-execs itself; `--check-update` still uses `check()`.
- Firmware version sidecar migration avoids re-download storms; failed refresh keeps installed package.

**Regressions:** `menu_open` normal-mode branch still has `PadEvent::Firmware` for Back quick-switch and `NextTheme`; keyboard F5/Enter/Delete unchanged.

**Evidence:** 81 unit + 4 remote e2e + 2 new local-HTTP e2e green. On-device verification remains open (Deck offline): verdict **APPROVED WITH CONDITION** — do not close the Deck-install item until `scp` + `--pad-probe` + R3 visual check succeed.
