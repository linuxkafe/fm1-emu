# T013 — Enlarged, searchable firmware menu + button LED anti-flicker

Status: deployed on Deck 2026-12-26 (0445fad82, release v0.7.1) — awaiting user
confirmation of the two perceptual outcomes (LED anti-flicker, on-screen search)
Reporter: user (2026-12-26): "o menu de firmware deve ficar maior e o texto mais
legível, deve ser possível também pesquisar. as luzes dos botões parecem
cintilar em demasia será do refresh?"

## Problem

1. The firmware menu overlay (`panel::draw_fw_menu`, region 800×560 centred) was
   small and its 2-scale centred text was hard to read against the busy panel
   behind it (the backdrop only dimmed the panel to 1/3 luminance).
2. There was no way to search/filter the firmware list — only D-pad/trackpad
   scrolling. On the Deck there is no physical keyboard, so search had to be
   touch- and type-free.
3. Button LEDs on the panel appear to flicker. Root-cause hypothesis to test:
   `led_shown()` averages each LED's lit fraction over ~40 ms of emulated time
   (`LED_SEEN_S`); a dim LED is a fast pulse train (~1 of 11 matrix columns
   lit, FM1_GLOW_NS ~1/24), so the 40 ms window catches a varying number of
   pulses frame to frame (SoC test: fraction wobbles 0.027..0.041). The GUI
   then maps fraction→brightness with a square root (`panel::bright`), which
   amplifies that wobble into a large perceptible tint change ~60×/s. The
   user's "será do refresh?" guess is directionally correct: it is a
   frame-refresh sampling effect of the multiplexed LED matrix, not a real
   light flicker on hardware.

## Acceptance criteria

- AC-1: menu card ≥ 1000×700 panel px; row text at scale 3 (21 px) on a solid
  dark card; selected row highlighted; star/running/cloud marks legible.
- AC-2: live search: filter by id or name, case-blind; keyboard typing and an
  on-screen touch keyboard (A–Z 0–9 - _ . + BKSP + CLR) both drive it;
  Backspace/Delete edit/clear. X/Y shortcuts yield to typing while a filter is
  active.
- AC-3: touch on a row selects it; touch on the star column toggles favorite
  (persisted); touch on the panel behind the menu no longer plays notes or
  turns knobs while the menu is open.
- AC-4: GUI smooths the LED fraction series (EMA ~150 ms; jumps > `LED_JUMP`
  follow instantly) so a dim LED's pulse-train wobble no longer reads as
  flicker; on/off events still land on the next frame. Emulation (SoC) timing
  is unchanged.
- AC-5: gates: `cargo test -p fm1-live` (unit + e2e) green, `cargo clippy
  -p fm1-live --all-targets` 0 errors; new unit tests for search punctuation,
  on-screen keyboard hit-testing, LED smoothing, and the enlarged menu
  geometry; Deck binary deployed, `--version`/`--check-update` verified.
- AC-6: version bump 0.7.0 → 0.7.1 and release `v0.7.1` published so the
  Deck's self-updater (T010) pulls it automatically.

## Hostile risks

- Typing a search character must not play a piano key: `win.get_keys()`
  (held-key → piano/button) is gated on `!menu_open`.
- The X/Y keyboard favourite/remove shortcuts conflict with typing "x"/"y";
  resolved by making them conditional on an empty filter.
- Row/star/keyboard hit regions must stay in lockstep between `fwm.rs`
  (pure hit-test) and `panel.rs` (draw) — single source of geometry constants
  in `fwm`.
- LED smoothing must not smear a real on/off: threshold `LED_JUMP` + instant
  follow. Must not break the dirty-check (`Drawn` compares `bright()` with a
  1/32 tolerance; a converged EMA moves far less than that, so no redraw
  storm).
- `fold()` in `panel::glyph` maps accented chars (ï, à, é …) to ASCII bases
  so firmware names like "Anemoïa" render; it must not change the behaviour
  of the 22 base glyphs used by existing labels (default-theme test guards it).

## Decision

Display-layer fix only: no change to `fm1-soc` LED accounting. The SoC keeps
emulating the multiplexed matrix faithfully; the GUI (and only the GUI)
damps the sampling wobble with a short EMA, which is what a real eye does
anyway.
