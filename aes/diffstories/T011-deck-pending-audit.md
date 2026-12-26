# T011 diffstory — AES audit of pending Deck items

## What changed
- `crates/fm1-live/src/gamepad.rs`:
  - `PadEvent::Menu` emitted by Start (btn 9).
  - `Pad::probe(secs)` prints raw `/dev/input/js*` button/axis events for diagnosis.
  - Header comment corrected (L3 = fine/normal, R3 = theme).
- `crates/fm1-live/src/main.rs`:
  - `--pad-probe` flag + USAGE lines (`--check-update`, `--update-now`, `--no-auto-update`, `--touch-probe`, `--pad-probe`).
  - `build_fw_menu()` shared by F5 and Start; Start opens/closes the firmware menu.
  - Menu gamepad key ids corrected to matrix ids emitted by `gamepad.rs`: A(12)=boot, B(13)=close, X(9)=favorite, Y(8)=remove; Back/Start close.
  - `--update-now` forces download+swap even at the current tag and exits without re-exec (no loop).
- `crates/fm1-live/src/firmware.rs`:
  - `<id>.ver` sidecar next to `<id>.fwsc` records installed version; `needs_firmware_update()` triggers re-download on version bump in `ensure_firmware` and `install_external`.
  - First-run migration writes sidecar without re-downloading cached packages; failed updates keep the installed package; `remove_firmware` removes sidecar.
- `crates/fm1-live/tests/self_update_e2e.rs` (new): local-HTTP hermetic test of `--check-update` (exit 2), `--update-now` (ELF swap + `.prev` backup), and forced re-pull below current version.
- `README-DECK.md`: controls table aligned with code, L3 speed toggle, `--pad-probe` troubleshooting, firmware auto-update section, update env vars.
- `aes/`: T011 ticket/plan/diffstory/verify/review, T010 status + verify/review, kanban.

## Why these files
Each edit closes a concrete mismatch between documented requirements and code paths: the Deck gamepad could not open or operate the firmware menu, `--update-now` contradicted its contract, and installed firmware versions were never refreshed.

## What was intentionally untouched
- `panel.rs`, `chord.rs`, `fwm.rs`, `touch.rs`, `updater.rs`, `firmware.rs` catalogue parsers, upstream core crates, and unrelated uncommitted `pi32v2` working-tree changes.

## Remaining risks
1. **Deck installation pending** — `ssh deck@steamdeck` fails with `No route to host` (Deck off/asleep). Release asset `v0.7.0/fm1-live-x86_64` is updated, so the user can pull it via `deck-install.sh` when online, or we can `scp` once reachable.
2. **R3 button number under Steam Input unverified on device** — `--pad-probe` is provided to settle it; `7dbf56d` fixed the known base-redraw bug but cannot be confirmed on hardware yet.
3. **Version sidecar format** — plain text `<id>.ver`; if a catalogue uses non-monotonic version strings it will re-download once whenever the string changes. No data loss (old package kept on download failure).
