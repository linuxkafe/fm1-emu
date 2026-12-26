---
ticket: T012
title: Deck xpad 11-button layout detection (R3/Start/L3/Select) — root cause of R3 and menu failures
sprint: sprint-02
priority: critical
status: done
created: 2026-12-26
---

# T012 — Deck native joystick button layout

## User ask
> "não muda nada ao carregar em R3"
> "verifica se as pendencias foram todas resolvidas com todo o rigor AES e instala a nova versão no Deck"
> "está acessível"

## On-device evidence (2026-12-26, deck@steamdeck)
- `jstest --normal /dev/input/js0`: `Joystick (Microsoft X-Box 360 pad 0) has 8 axes ... and 11 buttons (BtnA, BtnB, BtnX, BtnY, BtnTL, BtnTR, BtnSelect, BtnStart, BtnMode, BtnThumbL, BtnThumbR)` → button indices 0..10: Select=6, Start=7, Mode=8, L3=9, R3=10.
- `evtest /dev/input/event10` (same `input29` as `js0`): EV_KEY codes 304,305,307,308,310,311,314(BTN_SELECT),315(BTN_START),316(BTN_MODE),317(BTN_THUMBL),318(BTN_THUMBR); EV_ABS 0,1,2(ABS_Z=L2),3,4,5(ABS_RZ=R2),16,17(HAT0).
- `JSIOCGBUTTONS` ioctl on `/dev/input/js0` = 11; name = "Microsoft X-Box 360 pad 0".
- Before fix, startup log: `gamepad: opened /dev/input/js0 (11 buttons, Sdl layout, "")` → wrong mapping. After fix: `(11 buttons, Xpad layout, "Microsoft X-Box 360 pad 0")`.
- Window title verified with `xdotool search --name "FM-1" getwindowname`: `FM-1 · Anemoïa 2.4 — ...` and `state.json` = `{"id":"anemoa",...}` → last-used firmware persists, not stuck at felucca.

## Root cause
The Deck's inputplumber virtual pad exposes the classic Linux 11-button xpad layout, while `gamepad.rs` assumed the 12-button SDL/Steam Input layout (Select=8, Start=9, L3=10, R3=11). Consequently R3 (btn 10) toggled fine speed instead of cycling themes, nothing listened for btn 11, Start (btn 7) cycled the right knob instead of opening the menu, and Select (btn 6) cycled the right knob. L2/R2 were already correctly read from axes 2/5.

## Acceptance Criteria
- [x] Detect xpad 11-button layout via `JSIOCGBUTTONS` (and name) with sysfs name fallback; keep SDL 12-button layout support.
- [x] Map xpad buttons: 6=Select, 7=Start(Menu), 8=Mode(ignore), 9=L3(fine), 10=R3(NextTheme).
- [x] Extract `button_at(layout, n)` as pure function with unit tests for both layouts and emitted PadEvents.
- [x] `--pad-probe` prints detected layout, button count and device name.
- [x] Install on Deck and confirm `Xpad layout` in `fm1-live.log`, title shows booted firmware name, `--check-update` up to date.
- [ ] Physical button press on Deck (R3 theme change, Start menu) — requires user; mapping now proven by on-device button-number evidence + unit tests.

## Rollback
Revert T012 commit; no on-disk format changes.
