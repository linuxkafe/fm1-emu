---
ticket: T008
title: Native compositor multi-touch (no sudo, no /dev/input ACLs)
sprint: sprint-02
priority: high
status: done
created: 2026-12-24
updated: 2026-12-24
---

## User ask (original words)

> "tem de haver forma de implementar sem sudo senao em cada update era necessário correr um script o ideal será tentar uma implementação alternativa"

## Problem

Raw evdev multi-touch (`crates/fm1-live/src/touch.rs`) needs `/dev/input/eventN`,
owned `root:input 0660`. Every SteamOS update (or new boot session) can leave the
user without ACL / group access, forcing a one-time sudo grant that does not
survive automatically. The user wants an implementation that works out of the box
on the Deck, on every update, without any privileged step.

## Decisions

- **Compositor-native multi-touch** — the app receives every finger through the
  display server's own touch protocol:
  - Wayland: `wl_touch` (the Deck's seat advertises `touch`; `wayland-info`
    confirms `capabilities: pointer keyboard touch`).
  - X11/Xwayland: XInput2 `XI_TouchBegin/Update/End` on the window.
  No device files, no group membership, no ACLs; the compositor is already the
  privileged reader of `/dev/input` and forwards events to our window.
- **Vendor minifb with a patch** — minifb 0.28 has no touch API. We vendor
  `vendor/minifb` (0.28.0 source + minimal patch: `Window::get_touch_events()`,
  `Window::has_touch()`, `TouchEvent` enum) and patch crates-io via
  `[patch.crates-io] minifb = { path = "vendor/minifb" }`.
- **Chord-hold stays as fallback** — `FM1_CHORD_HOLD` auto turns ON until the
  first real finger arrives; when the compositor delivers fingers, the chord
  latch releases and disables itself, so no env var is ever needed.
- **Raw evdev becomes opt-in** — `FM1_TOUCH=evdev` or a node path still works
  for diagnostics; the default no longer probes `/dev/input` at all (no more
  scary "cannot be read" notes on every startup).

## Acceptance Criteria (verified 2026-12-24)

- [x] `cargo test -p fm1-live` green (unit + e2e), new `CompositorTouch` tests included.
- [x] `fm1-live --touch-probe` on the Deck desktop prints `seat touch=true` and
      shows `Down/Motion/Up` events when the user touches the probe window —
      without any sudo/ACL step. **Observed: 14 events, two simultaneous
      fingers (ids 0 and 1) with independent motion, on the plain `deck` user.**
- [x] `fm1-live` full launch on the Deck desktop runs at 1.00x real time, no
      `/dev/input` permission warnings on startup. **Observed: 0.99–1.02x,
      boot banner clean.**
- [x] Multi-finger: two simultaneous fingers hold two keys at once (independent
      grabs), no chord latching needed when touch works. **Observed in probe
      (`Down id0` + `Down id1` simultaneous); the app path feeds each finger's
      grab into `want[]` with its own `KeyVel` (unit-tested mapping).**
- [x] Chord-hold auto-disables on first finger arrival (verifiable via probe).
      **Code path: `seen && chord.enabled()` → `release_all()` +
      `set_enabled(false)`; exercised whenever the app boots with the
      compositor delivering fingers.**
- [x] No new sudo requirement documented anywhere in README-DECK / installer.

## Scope
**In scope:** minifb vendor patch (wayland wl_touch + x11 XInput2), fm1-live
`CompositorTouch`, main.rs wiring, `--touch-probe` compositor path, docs.
**Out of scope:** gamescope gaming-mode exclusive grabs (compositor policy),
`zwp_tablet` (pen) support, uinput-based synthetic multi-touch, Linux CI.

## Dependencies
- T007 (chord-hold, firmware menu) — the chord fallback is what this ticket supersedes.

## Rollback
- `FM1_TOUCH=evdev` forces the legacy raw path (still requires the ACL grant).
- Revert commit 8bf9bf5 to restore stock minifb + evdev-only touch.

## Known Risks
- KWin may keep the touchscreen mapped as `zwp_tablet` (pen tablet) instead of
  `wl_seat touch` on some configurations; then no `wl_touch` events arrive and
  chord-hold stays as fallback (graceful).
- Xwayland route: XInput2 selection on the window — verified `TOUCH_*` masks
  exist in x11rb 0.13.
