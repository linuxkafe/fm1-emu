# T013 — Critical review

**Correctness (menu):** `fw_menu_region()` now returns a single source of truth `(60, 30, 1160, 760)` — ≥1000×700,
meeting AC-1. Rows are drawn left-aligned at scale 3 on a solid dark card (`0x141d27`), so text no longer competes with
the busy panel behind it. The on-screen keyboard geometry and its hit-test (`fwm::search_key_at`) live in `fwm.rs` and are
consumed by both the touch handler (`menu_tap`) and the mouse handler, so the three surfaces (touch, mouse, keyboard)
share one pure hit-test instead of three divergent copies. `filter_char` accepts the firmware id punctuation
(space, `-`, `_`, `.`), and `filter_back`/`filter_clear` are exposed for the touch keyboard's BKSP/CLR and the physical
Backspace/Delete. The X/Y favourite/remove shortcuts are gated on an empty filter (`m.filter().is_empty()`), so typing
"x"/"y" searches instead of triggering the shortcut — the documented conflict resolution.

**Correctness (LED):** `smooth_leds` is a per-LED EMA (`k = 1 - exp(-dt/0.15)`). The jump threshold `LED_JUMP = 0.05`
makes a real on/off land on the next frame (the test asserts `prev[3] == 0.09` immediately after the jump, then `0.0`
immediately after). The `dt` clamp to `[0.001, 0.1]` guards against a first-frame huge delta and a stalled clock. The
dirty-check redraw tolerance (1/32 ≈ 0.031) is larger than a converged dim-LED wobble, so no redraw storm. This is
display-layer only — `fm1-soc` LED accounting is untouched, satisfying the "emulation timing is unchanged" decision.

**Evidence:** 4 new unit tests (punctuation/backspace filter, on-screen keyboard hit-test incl. inert margins, LED
smoothing on/off follow, enlarged left-aligned menu). 88/4/2 e2e + self_update green. The flicker root cause was traced
to the SoC test's observed fraction wobble (0.027..0.041), matching the user's "será do refresh?" guess.

**Simplicity:** no new dependency. `fold()` centralises accented-letter mapping (so "Anemoïa" renders) in one match;
the new 5x7 glyphs (`: ( ) * ★ ☆ _ ?`) are data. ~536 insertions across 5 files, most in the panel draw path.

**Residual risk:** The on-hardware LED perception and live search UX are unconfirmed (no operator input during this run).
A very fast real LED toggle faster than the 150 ms EMA window would be slightly lagged, but `LED_JUMP` keeps genuine
on/off instant, so this is cosmetic only. `fm1-soc` intentionally unchanged.

Verdict: **APPROVED WITH CONDITION** — close on user confirmation of LED anti-flicker and on-screen search on the Deck.
