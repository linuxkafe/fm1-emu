# T013 — Verify

## Host gates (2026-12-26)
- `cargo test -p fm1-live` (`FM1_GIT=T013-verify`): **88 unit + 4 remote_e2e + 2 self_update_e2e passed, 0 failed**.
  New tests: `search_accepts_id_punctuation_and_backspaces_it`, `on_screen_keyboard_hits_letters_digits_and_special_keys` (fwm),
  `led_smoothing_damps_dim_wobble_but_follows_a_real_on_off_at_once`, `firmware_menu_is_large_and_text_is_left_aligned_inside_it` (panel).
- `cargo clippy -p fm1-live --all-targets`: 0 errors (2 pre-existing warnings carried from T012: `unused_mut` theme, unused `i` in gamepad Enc branch).
- Version bump `Cargo.toml`/`Cargo.lock` 0.7.0 → 0.7.1 so the deployed Deck binary's self-updater (T010) will pull the release.

## Root-cause check (LED flicker)
`crates/fm1-soc/src/periph.rs`: `LED_SEEN_S = 0.04` — `led_shown` averages the LED lit-fraction over ~40 ms of
emulated time. A dim LED is a fast pulse train of the multiplexed matrix (~1 of 11 columns lit), so the 40 ms
window catches a varying number of pulses frame to frame (SoC test observes fraction wobble 0.027..0.041).
`panel::bright()` applies a square root, amplifying that small wobble into a large tint change at ~60 Hz →
perceived flicker. Confirmed GUI-side sampling effect, not a hardware bug; fix is display-layer only
(`panel::smooth_leds`, EMA ~150 ms, `LED_JUMP = 0.05` threshold for instant on/off follow). `fm1-soc` untouched.

## Deck gates (2026-12-26 15:52 GMT, deck@steamdeck)
- Release published: `v0.7.1` on `linuxkafe/fm1-emu` (asset `fm1-live-x86_64`); built from clean commit `0445fad82`.
- `scp target/release/fm1-live deck@steamdeck:~/bin/fm1-live`; SHA-256 `0dfaa14fdeeba123af9f7530047faf28ee5b67b4e0804b3ea4d042a5ee784e28` matches the release asset and local build.
- `~/bin/fm1-live --version`: `fm1-live 0.7.1 (0445fad82, 2026-12-26T15:48:24+00:00)`; `--check-update`: `up to date` (exit 0).
- Desktop launch via `~/bin/start.sh` (PID 6247, `DISPLAY=:0 XDG_RUNTIME_DIR=/run/user/1000`): clean run,
  window on X display `:1` (Big Picture internal screen): title `FM-1 · Acoustic Guitar 1.0 — 1.02x real time |
  240 MHz | audio 52 ms queued (target 50), 0 underruns`; log `gamepad: opened /dev/input/js0 (11 buttons,
  Xpad layout, "Microsoft X-Box 360 pad 0")`; `state.json` = `acousticguitar` (user's last-used firmware;
  last-firmware boot path intact after the UI work).
- Note: since T012 the user switched their last-used firmware from `anemoa` to `acousticguitar` — expected state
  change, not a regression.

**Not verified yet:** on-hardware LED flicker perception and live search via the on-screen touch keyboard —
operator confirmation pending. Verdict: **PASS (code + gates + deploy)**; user confirmation of the two
perceptual outcomes pending.
