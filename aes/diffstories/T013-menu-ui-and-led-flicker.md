# T013 diffstory — enlarged, searchable firmware menu + LED anti-flicker

## What changed
- `crates/fm1-live/src/fwm.rs`:
  - `VISIBLE = 12` replaces hardcoded `12` at every call site; `KEY_*` constants + `KEY_ROW_*` strings define the
    on-screen keyboard geometry; `SearchKey` enum + pure `search_key_at()` hit-test.
  - `filter_char` now accepts firmware-id punctuation (space, `-`, `_`, `.`); new `filter_clear()`; `apply_filter`
    uses `VISIBLE`.
  - 2 new unit tests: punctuation/backspace filter behaviour; on-screen keyboard hit-test (letters, digits,
    BKSP, CLR, inert margins).
- `crates/fm1-live/src/panel.rs`:
  - `fw_menu_region()` → `(60, 30, 1160, 760)`; new `FW_MENU_ROW_H = 44`; `draw_fw_menu` redrawn as a solid dark card
    with header, always-visible SEARCH bar, scale-3 left-aligned rows (star column + running/cloud marks), zebra striping,
    selection bar, scrollbar, and a 3×16 on-screen touch keyboard (`fwm::KEY_*`).
  - `text_left()` helper; `fold()` maps accented letters to ASCII bases (so "Anemoïa" renders); new 5x7 glyphs
    `: ( ) * ★ ☆ _ ?`.
  - `smooth_leds()` (~150 ms EMA) + `LED_JUMP = 0.05`; 2 new unit tests (LED smoothing on/off follow; enlarged menu
    left-alignment + size invariant).
- `crates/fm1-live/src/main.rs`:
  - Nested `menu_tap()` routes touch/mouse taps through `fwm::search_key_at` (keyboard) then the row body/star column,
    gated on `menu_open`; the panel's synth hit/grab is suppressed while the menu is open.
  - Physical keyboard while the menu is open: A–Z / 0–9 / space / `-` / `.` type the search; Backspace = filter back,
    Delete = clear; X/Y favourite/remove only when the filter is empty.
  - `win.get_keys()` piano/button held-key polling suppressed while `menu_open`.
  - `led_smooth` state + `last_frame` in the draw loop feed `panel::smooth_leds`.
  - All `move_sel(_, 12)` call sites now use `fwm::VISIBLE`; trackpad menu scroll step uses `panel::FW_MENU_ROW_H`.
- `Cargo.toml` + `Cargo.lock`: workspace version 0.7.0 → 0.7.1 so the deployed Deck binary's T010 self-updater pulls the release.
- `README-DECK.md`: firmware menu section enlarged — search (keyboard + on-screen touch keyboard), star-column tap,
  X/Y yield to typing, Delete/Backspace search editing; new "Button LED anti-flicker" section; removed stale `btn N` numbers.
- `aes/`: T013 ticket / verify / review / diffstory; kanban `current_ticket: T013`.

## Why these files
The user asked for three things: a larger, more legible menu; a way to search it; and an answer to "as luzes dos
botões parecem cintilar em demasia, será do refresh?". The menu + search are pure `panel.rs`/`fwm.rs`/`main.rs` GUI
changes. The flicker was traced (via the SoC test's LED fraction wobble 0.027..0.041 over `LED_SEEN_S = 0.04`) to a
frame-refresh sampling effect of the multiplexed LED matrix amplified by `bright()`'s square root — so the fix is a
GUI-side EMA, not a change to `fm1-soc` emulation timing. The version bump is what makes the Deck's self-updater
(T010) deliver the new binary.

## What was intentionally untouched
All `fm1-soc` LED/matrix accounting, `fm1-core`/`fm1-isa`/`fm1-map`/`fm1-emu` upstream logic, the T012 gamepad layout
detection, the firmware catalog/downloader, and the ~40 unrelated uncommitted `pi32v2`-era files under `crates/fm1-*`.

## Remaining risks
- On-hardware confirmation of LED anti-flicker and on-screen search UX is still with the operator.
- A real LED toggle faster than the ~150 ms EMA is lagged, but `LED_JUMP` keeps genuine on/off instant — cosmetic only.
- The on-screen keyboard occupies the bottom of the card; with `VISIBLE = 12` rows + search bar + header, the card is
  760 px tall, so it fits within the panel without covering the firmware display.
