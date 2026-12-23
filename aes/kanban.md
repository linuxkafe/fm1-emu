---
project: sdfm1
created: 2026-12-23
current_sprint: sprint-01
current_ticket: T006
---

# sdfm1 Kanban

## Goal
Steam Deck FM-1 emulator based on `fm1-emu` (fork), with Deck-friendly controls (joysticks->rotary knobs, touchscreen), easy firmware switching, and automatic firmware updates.

## Backlog
- [ ] T005: Package for Steam Deck (desktop entry, Steam non-Steam shortcut, install script)
- [ ] T006-deploy: Deploy T006 build to Deck + physical validation (touch/gamepad/full-panel)

## Sprint 01 (active)
- [x] T001: Fork baseline + Deck run + firmware manager (download/switch) MVP
- [x] T002: Deck gamepad/joystick mapping for encoders/knobs/buttons (via /dev/input/js0)
- [~] T003: Touchscreen UX polish → single-pointer done; **multitouch** now T006 (open)
- [~] T004: Auto-update firmware catalog + packages (catalog/packages done; binary auto-update not)
- [~] T006: Deck display fit, knob selection marker, gentler joysticks, multitouch — code + unit
  tests done and deployed to Deck (14:47); awaiting user's Gaming Mode validation + evdev grant

## Done
- T001 firmware manager, Deck headless smoke, last-firmware boot (deployed, validated headless).
- T006 code: whole-panel blit fix, selected-knob ring, gentler + tunable joysticks, raw-evdev
  multitouch + `--touch-probe` + `scripts/deck-touch-acl.sh`, hermetic firmware test. Deployed;
  headless + `--touch-probe` verified on Deck (graceful fallback, grant hint printed).
