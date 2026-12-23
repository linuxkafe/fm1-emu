---
ticket: T006
title: Deck display fit, knob selection marker, gentler joysticks, multitouch
sprint: sprint-01
priority: high
status: in-progress
created: 2026-12-23
updated: 2026-12-23
---

# T006 — Deck UX: full-panel display, selected-knob marker, gentler joysticks, multitouch

## Context
User feedback on the Deck (Gaming Mode) after T001/T003: "só aparece parte do ecrã", "touchscreen
continua sem funcionar", "joysticks muito sensíveis", "ao alternar entre knobs deve estar marcado o
knob selecionado", and now "deve também suportar multi touch". This ticket is the fix+feature unit for
that feedback loop.

## Hostile Analysis (Phase 1)

INSIGHTS CONSULTED: none (fresh hardware probes this session, see evidence below).

ASSUMPTIONS I'M MAKING (with uncertainty classification):
- [KNOWN] `main.rs:2417` (before fix) blitted the panel at its native 1280×820 into a *smaller* window
  with minifb `ScaleMode::UpperLeft`. minifb-0.28.0 `image_upper_left` copies only the top-left
  `dst×dst` region → the panel was literally cut off. Evidence: minifb source
  `src/os/posix/x11.rs:890` + `common.rs` `image_upper_left`. This is the root cause of "só aparece
  parte do ecrã" in every mode.
- [KNOWN] The Deck's `/sys/class/graphics/fb0/virtual_size` is `800,1280` (portrait); the panel is
  landscape → swapped. Evidence: `ssh deck@steamdeck 'cat /sys/class/graphics/fb0/virtual_size'`.
- [KNOWN] The Deck touchscreen is FTS3528 (`/dev/input/event7`, `properties=2` = INPUT_PROP_DIRECT,
  abs capability bits incl. 53/54 = ABS_MT_POSITION_X/Y, 47 = ABS_MT_SLOT, 57 = ABS_MT_TRACKING_ID →
  MT Type B). Evidence: sysfs `capabilities/abs` = `0x3273800000000003` and `properties` = 2.
- [KNOWN] `deck` user is NOT in `input` group; `/dev/input/event7` is `crw-rw---- root:input` → not
  readable without a grant. `/dev/input/js0` has an explicit `user:deck:rw-` ACL (why the gamepad
  works). Evidence: `getfacl`, `id`.
- [ASSUMED] In Gaming Mode the window sits at screen origin (0,0), so evdev screen coords == window
  coords. Impact if false: multitouch offsets; mitigated by `FM1_TOUCH_ORIGIN` env + probe output.
- [ASSUMED] The FTS3528's native axes are portrait (max_x < max_y) and the display is landscape, so
  raw MT needs a 90°-class rotation. Impact if false: touch lands transposed; mitigated by
  `FM1_TOUCH_ROT` env and the `--touch-probe` diagnostic.
- [UNKNOWN] Whether gamescope holds an exclusive grab on event7 in Gaming Mode. Impact: evdev reads
  yield nothing; the single-pointer (mouse) path remains as fallback.

WHAT WASN'T SPECIFIED (that matters):
- Which finger → which knob/key is unspecified; each finger is an independent pointer (chords and
  simultaneous knobs), which is the standard synthesizer expectation.

ALTERNATIVES I DIDN'T CHOOSE (and why):
- XInput2 raw touch through X11: rejected — minifb hides the X connection, requires dlopen'd libXi
  FFI, and gamescope may not forward MT to X11 clients at all. evdev is direct and testable.
- Wayland backend for MT: rejected — minifb exposes no multi-touch API; only one pointer.
- Root-mode ACL via udev on every boot: offered in `scripts/deck-touch-acl.sh` but the grant is
  one-time, user-run (sudo needs a password we don't have).

INVITE CONTRADICTION:
- If `win.get_size()` on X11 reports the *unscaled* size under gamescope's Xwayland (i.e. the window
  is bigger than the visible area), the letterbox math still holds but the panel would appear smaller
  — the `--touch-probe`/`FM1_ZOOM` knobs let the user compensate. I would be surprised if the fix
  regresses the display; it removes the crop entirely.

RISKS & SIDE EFFECTS:
- evdev MT bypasses Steam Input: in Gaming Mode the OS touch-UI (QAM swipe) still works because we
  do not grab the device.
- Touch and mouse double-trigger: suppressed by disabling the minifb pointer while any finger is down.
- evdev records are 24 bytes only on 64-bit Linux; the reader is Linux-gated and checked at runtime.

COST OF BEING WRONG: MEDIUM — worst case, multitouch is inert (no permission) and the user keeps
single-pointer touch; display/selection/gamepad fixes are independent and low-risk.

## Acceptance Criteria
- [ ] Whole panel visible on Deck in Gaming Mode (no crop); window letterboxed, not clipped.
      *(code done — `win.get_size()` blit; on-device confirmation pending.)*
- [x] Joystick knob turning is gentle: ~0.42 deadzone, cubic response, 4 clicks/s full deflection
      (fine 1.2), overridable via FM1_PAD_* without rebuild.
- [x] The knob a stick controls is visibly marked (ring) while its side is selected.
- [ ] Multitouch: two or more simultaneous fingers can hold keys/chords and turn knobs at once,
      read from the FTS3528 evdev node (MT Type B); graceful fallback + hint when unreadable.
      *(code + unit tests done; on-device confirmation blocked on the evdev grant.)*
- [x] Unit tests: fit letterbox contract, MT Type B parse, rotation mapping.

## Verification log (2026-12-23)
- `cargo fmt -p fm1-live`, `cargo clippy -p fm1-live --all-targets` (0 errors), `cargo test -p
  fm1-live` → 60 unit + 4 e2e pass, `cargo build -p fm1-live --release` clean.
- Pre-existing firmware test `fw_says_why_it_finds_no_firmware` repaired to be hermetic (it had
  started hitting the real network + the user's home dir as a side effect).

## Scope
**In scope:** `main.rs` blit/sizing, `fit.rs`, `panel.rs` selection marker, `gamepad.rs` tuning,
new `touch.rs` + `scripts/deck-touch-acl.sh` + `--touch-probe`, tests, docs (`environment.md`).
**Out of scope:** XInput2, Wayland MT, Steamworks, binary auto-update, tabs (dropped by user).

## Dependencies
- One-time root grant on the Deck (user) for evdev: `scripts/deck-touch-acl.sh` (sudo needed).

## Rollback
Revert the commit; remove `touch.rs` (module gated, no behaviour change without it).

## Known Risks
- Permission grant may not persist across reboots without the udev rule; the app prints the hint.
- Orientation/rotation of raw MT may need a one-off env tweak per firmware of the panel; probe
  provided.
