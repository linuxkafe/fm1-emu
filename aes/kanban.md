---
project: sdfm1
created: 2026-12-23
current_sprint: sprint-02
current_ticket: T013
---

# sdfm1 Kanban

## Goal
Steam Deck FM-1 emulator based on `fm1-emu` (fork), with Deck-friendly controls (joysticks->rotary knobs, touchscreen), easy firmware switching, and automatic firmware updates.

## Backlog
- [x] T005: Package for Steam Deck (desktop entry, Steam non-Steam shortcut, install script)
      done: `scripts/deck-install.sh` creates `~/bin/fm1-live`, `start.sh`,
      `fm1.desktop` in Steam Desktop Shortcuts, and downloads the x86_64 release
- ~~T009: `zwp_tablet` fallback~~ — **CANCELLED**: T008 on-device probe confirmed
      KWin delivers FTS3528 via `wl_touch` (seat touch=true, two simultaneous
      fingers observed), so the tablet-only contingency of review F2 did not materialize.

## Sprint 02 (active)
- [x] T007: Chord-hold (fallback multi-key), firmware menu (favorites), R3 theme cycling, icon + image, one-click installer
- [x] T008: Native compositor multi-touch (wl_touch / X11 XInput2) — no sudo, no /dev/input ACLs
      done+deployed: 8bf9bf5, a2e320e; on-device probe confirmed two simultaneous
      fingers via wl_touch (seat touch=true, 14 events incl. Down id0+id1), 0.99x real time
- [x] T010: Automatic app self-update (check release, download, swap, restart)
      done: updater.rs (semver compare, ELF check, atomic rename + .prev backup),
      --check-update/--update-now/--no-auto-update, background thread at startup;
      e2e local-HTTP test added in T011; release v0.7.0 asset updated
- [x] T011: AES audit of pending Deck items — deployed on Deck 2026-12-26. Fixes: Start opens
      firmware menu, A/B/X/Y ids aligned, installed firmware version sidecar auto-update,
      --update-now forced re-pull without loop, --pad-probe for R3 diagnosis.; L3 toggles fine/normal speed for knobs
- [x] T012: Deck xpad 11-button layout — root cause of R3/Start failures found on device
      (`jstest`/`evtest`: Select 6, Start 7, Mode 8, L3 9, R3 10; triggers axes 2/5).
      Layout autodetect + pure button_at mapping + 3 unit tests; deployed, log confirms
      `Xpad layout`, window title shows `Anemoïa 2.4`. Physical R3/Start press pending user.
- [ ] T013: Enlarged, searchable firmware menu + button LED anti-flicker
      wip: larger high-contrast menu card (1160×760) with scale-3 left-aligned rows, live
      search (physical keyboard + on-screen touch keyboard A–Z 0–9 -_. + BKSP/CLR),
      star-column tap to favorite, X/Y yield to typing; LED flicker root-caused to
      `LED_SEEN_S=0.04` fraction wobble amplified by `bright()` sqrt, fixed GUI-side with
      a ~150 ms EMA (`panel::smooth_leds`, `LED_JUMP=0.05`) — SoC untouched. Version
      bumped 0.7.0→0.7.1 so the Deck self-updater (T010) delivers it. Deployed to Deck
      2026-12-26 15:52 (0445fad82, release v0.7.1; --check-update up-to-date, Xpad log
      line, title `Acoustic Guitar 1.0` on display :1). User confirmation of
      anti-flicker + on-screen search pending.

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
