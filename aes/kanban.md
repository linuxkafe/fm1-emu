---
project: sdfm1
created: 2026-12-23
current_sprint: sprint-02
current_ticket: T008
---

# sdfm1 Kanban

## Goal
Steam Deck FM-1 emulator based on `fm1-emu` (fork), with Deck-friendly controls (joysticks->rotary knobs, touchscreen), easy firmware switching, and automatic firmware updates.

## Backlog
- [ ] T005: Package for Steam Deck (desktop entry, Steam non-Steam shortcut, install script)
- [ ] T009: (contingent) `zwp_tablet`/tablet fallback if KWin routes FTS3528 as
      pen-tablet only and `wl_touch` stays silent (see T008 review F2)

## Sprint 02 (active)
- [x] T007: Chord-hold (fallback multi-key), firmware menu (favorites), R3 theme cycling, icon + image, one-click installer
- [ ] T008: Native compositor multi-touch (wl_touch / X11 XInput2) — no sudo, no /dev/input ACLs
      in-progress: code+tests done (8bf9bf5, a2e320e), release v0.7.0 refreshed;
      on-device probe re-test owed (Deck offline 2026-12-24 15:30Z)

## Sprint 01 (completed)
- [x] T001: Fork baseline + Deck run + firmware manager (download/switch) MVP
- [x] T002: Deck gamepad/joystick mapping for encoders/knobs/buttons (via /dev/input/js0)
- [x] T003: Touchscreen UX polish
- [x] T004: Auto-update firmware catalog + packages
- [x] T006: Deck display fit, knob selection marker, gentler joysticks, multitouch — code + unit tests
  done and deployed to Deck (14:47); awaiting user's Gaming Mode validation + evdev grant

## Done
- T001 firmware manager, Deck headless smoke, last-firmware boot (deployed, validated headless).
- T006 code: whole-panel blit fix, selected-knob ring, gentler + tunable joysticks, raw-evdev
  multitouch + `--touch-probe` + `scripts/deck-touch-acl.sh`, hermetic firmware test. Deployed;
  headless + `--touch-probe` verified on Deck (graceful fallback, grant hint printed).
- T007: chord.rs (chord-hold), fwm.rs (firmware menu), gamepad.rs (R3 theme cycle), main.rs
  (menu state + render, chord wiring, theme cycling), icon + banner art, deck-install.sh.
