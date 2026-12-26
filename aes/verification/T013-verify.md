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

## Deck gates (2026-12-26, deck@steamdeck)
- (filled after deploy: `--version` 0.7.1, SHA, `--check-update`, desktop launch, log line, `state.json`)

**Not verified yet:** on-hardware LED flicker perception and live search via the on-screen touch keyboard —
operator confirmation pending. Verdict: **PASS (host gates)**; Deck deploy + user confirmation pending.
