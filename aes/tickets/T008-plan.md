# T008 plan — Native compositor multi-touch (no sudo)

## Phase 1 — Hostile Analysis

**INSIGHTS CONSULTED:** T007 diffstory (chord-hold design), T006 ticket (raw evdev
multi-touch), `wayland-info` output from the Deck (seat0 `capabilities: pointer
keyboard touch`).

### Assumptions

- [KNOWN] The Deck's `wl_seat` advertises the `touch` capability — verified on the
  device with `wayland-info`. Calling `seat.get_touch()` is safe there.
- [KNOWN] `wl_seat.get_touch` on a seat without the capability is a **protocol
  error** (kills the client) — per the protocol docs in the generated
  `wayland_client` bindings (`wl_seat::Error::MissingCapability`).
- [ASSUMED] KWin forwards touch from the FTS3528 via `wl_touch` rather than only
  via `zwp_tablet` (the `wayland-info` dump shows the FTS3528 under
  `zwp_tablet_manager_v2` AND the seat carries `touch`). If false, zero `wl_touch`
  events reach our window; impact: chord-hold stays as fallback (graceful, but
  the ticket's headline goal fails).
- [INFERRED] X11/Xwayland route works without privileges: XInput2 touch events
  are selected on the window over the X protocol — no `/dev/input` involved.
- [UNKNOWN] Whether the probe's first zero-event run was caused by the user not
  touching, by the probe window not being committed to the compositor, or by the
  FTS3528 being mapped as pen-tablet only.

### What wasn't specified

- Whether gaming-mode (gamescope) must also work: gamescope holds the
  touchscreen for its own gestures; the app is a non-Steam desktop launch, so we
  target the Plasma desktop. Out of scope.
- Whether `zwp_tablet` (stylus) should ever be exposed — not requested.

### Alternatives I didn't choose

- **Option A: keep sudo ACL, re-run on every update** — rejected: the user
  explicitly wants this to stop requiring sudo; also ACLs on `/dev/input` do not
  survive SteamOS updates (files are recreated).
- **Option B: run the whole app under a small privileged helper (setuid/udev
  rule writing to a FIFO)** — rejected: adds a new attack surface, needs root to
  install, and is far more code than the compositor path.
- **Option C: `uinput` synthetic events from a root helper** — rejected: same
  class of problem as B.
- **Option D: read `/dev/input` via the compositor's `zwp_linux_dmabuf`-style
  shared device (e.g. `ext` protocols)** — no such protocol exists for raw
  input; rejected.
- **Option E: patch minifb in-tree (our own `Window` wrapper around
  wayland-client 0.29.5 already used via ashpd)** — rejected: minifb's window
  owns the event queue; a second `Display` on the same socket would race the
  socket read with minifb's `dispatch_pending`. Vendoring minifb and patching
  the seat setup keeps a single event queue and single connection.

### Invited contradiction

The weakest link is the [ASSUMED] KWin-forwarding-touch-via-wl_touch claim.
Disproving test: run `--touch-probe` on the Deck and touch the probe window. If
`seat touch=true` but still zero events, the compositor routes FTS3528 as
`zwp_tablet` only, and we need a tablet protocol (out of scope) or the evdev
opt-in. The first probe run printed zero events — but the probe window may never
have been mapped (no committed buffer), so that run is **inconclusive**, not
evidence against wl_touch.

### Claim types

- Empirical: `wl_seat` capabilities on the Deck (measured).
- Normative: "compositor-native is the right default" (trade-off: we vendor
  minifb — larger dependency footprint — in exchange for zero-privilege touch).

### Risks & side effects

- Vendored minifb diverges from upstream 0.28.0: future upgrades require re-applying
  the patch (documented in `vendor/minifb/README`).
- Calling `seat.get_touch()` unconditionally crashes clients on seats without
  touch (e.g. a headless CI box or an X11-only machine with only a mouse).
  → Mitigation: read `wl_seat.capabilities` first, bind `wl_touch` only when
  the `touch` bit is set.
- Double input: the compositor may also deliver a synthetic pointer for the
  first finger → our `touch_live` suppression + 180 ms cooldown.

### Cost of being wrong

**Medium.** No data loss; worst case = fall back to chord-hold (existing
behavior) or keep the evdev opt-in. But if the `get_touch` guard is wrong on a
headless environment, `fm1-live` would crash at startup — that's why the
capability guard + `has_touch()` diagnostic exist.

## Phase 2 — Solution Proposal (implemented as of 8bf9bf5 + fixes)

1. `vendor/minifb` — minifb 0.28.0 source patched:
   - new public `minifb::TouchEvent` enum and `Window::get_touch_events()`.
   - Wayland: `WaylandInput` now binds `wl_touch` **only when the seat's
     capabilities include touch** (guards the protocol error); events are funneled
     through the same event queue as keyboard/pointer. `Window::has_touch()`.
   - X11: new `xi_touch.rs` — a private x11rb connection selects
     `XI_TouchBegin/Update/End` (`XIAllDevices`) on the minifb window and polls
     them; no interference with minifb's Xlib loop.
   - Other platforms: no-op stubs (empty `Vec<TouchEvent>`), so the API compiles everywhere.
2. `crates/fm1-live/src/touch.rs`:
   - `CompositorTouch` — turns `Vec<TouchEvent>` into per-finger `Contact`s
     (unit-tested: down/motion/up/cancel, ids, seen flag).
   - `Touch::new()` (raw evdev) is now **opt-in**: unset `FM1_TOUCH` → `None`
     (compositor default); `off` → disable; `evdev` → scan; node path → open it.
   - `--touch-probe`: with raw evdev unset, opens a **committed-buffer** window
     (960×540, visible blue field, red dots where fingers are) and prints every
     native touch event plus the seat's touch capability; with `FM1_TOUCH` set,
     falls back to the evdev probe.
3. `crates/fm1-live/src/main.rs`:
   - fingers now come from `comp_touch.poll(win.get_touch_events())` unless raw
     evdev was explicitly requested; each finger keeps its own grab/velocity.
   - finger grabs enter the `want[]` key set with per-finger velocity
     (`KeyVel`), so multi-finger chords sound without chord-hold.
   - `suppress_pointer` = active contacts **or** ≤180 ms after the last one
     (eats the compositor's synthetic shadow pointer, no double notes).
   - On the first real finger (`seen`), an enabled auto chord-hold releases its
     latched keys and disables itself.
4. Docs: `README-DECK.md` + `scripts/deck-install.sh` no longer document sudo /
   input-group steps; `--touch-probe` is the diagnostic.

### Verification criteria

- `cargo test -p fm1-live` (unit + e2e) green, including the new
  `compositor_touch_tracks_each_finger_independently` test.
- On the Deck: probe window is **visible** (committed buffer), `seat touch=true`,
  and touching it prints `Down`/`Motion`/`Up` lines; zero sudo anywhere.
- Full launch: `1.00x real time`, no `/dev/input` warnings in the boot banner.

### What is NOT changed

- `fwm.rs`, `gamepad.rs`, `firmware.rs`, `chord.rs` (fallback semantics intact).
- The raw evdev parser (only its default enablement flips to opt-in).
- Any upstream `fm1-core`/`fm1-soc` workstream (pi32v2 files stay uncommitted).
