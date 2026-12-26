# T012 — Verify

## Host gates
- `cargo test -p fm1-live` (`FM1_GIT=<head>-dirty`): **84 unit + 4 remote_e2e + 2 self_update_e2e passed, 0 failed**. New: `sdl_layout_maps_standard_12_button_gamepad`, `deck_xpad_layout_maps_start_7_l3_9_r3_10`, `xpad_buttons_emit_menu_fine_and_theme_events`.
- `cargo clippy -p fm1-live --all-targets`: 0 errors.
- `cargo build --release -p fm1-live`: OK (`fm1-live 0.7.0 (3cb8a421e-dirty, 2026-12-26T14:23:39+00:00)`).

## Deck gates (2026-12-26, deck@steamdeck)
- `scp target/release/fm1-live deck@steamdeck:~/bin/fm1-live`, SHA-256 `23544029…3e66337`.
- `~/bin/fm1-live --version`: `fm1-live 0.7.0 (3cb8a421e-dirty, ...)`; `--check-update`: `up to date` (exit 0).
- Desktop launch via `~/bin/start.sh` (5 s, `DISPLAY=:0 WAYLAND_DISPLAY=wayland-0`): clean run, log `gamepad: opened /dev/input/js0 (11 buttons, Xpad layout, "Microsoft X-Box 360 pad 0")`.
- X11 window title: `FM-1 · Anemoïa 2.4 — 1.00x real time | ...`; `~/.local/share/fm1-emu/state.json` = `{"id":"anemoa","path":".../anemoa.fwsc"}`.
- `jstest`/`evtest` established actual button numbers 0..10 (Select 6, Start 7, Mode 8, L3 9, R3 10).

## Final parity (2026-12-26 14:29 GMT)
- Re-deployed final release binary `92ed64dc7-dirty` to `deck@steamdeck:~/bin/fm1-live`; SHA-256 `b4526eda39436dc4f0b90b025574b1edc7f086875b2a5023bbdeb554d67913b6` matches `v0.7.0/fm1-live-x86_64` and local `target/release/fm1-live`.
- `--check-update`: `up to date` (exit 0); `state.json` = `anemoa`.
- Desktop launch of the final binary: window title `FM-1 · Anemoïa 2.4 — ...`, log `gamepad: opened /dev/input/js0 (11 buttons, Xpad layout, "Microsoft X-Box 360 pad 0")`.

**Not verified:** physical R3 / Start press on hardware (no operator input during run); `--pad-probe` available to capture raw press events if needed. Verdict: **PASS (code + device layout + final deploy)**, hardware press pending user confirmation.
