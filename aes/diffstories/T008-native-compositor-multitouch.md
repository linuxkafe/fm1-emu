# T008 diffstory — Native compositor multi-touch (no sudo)

## What changed

Commits: `8bf9bf5` (base) + `a2e320e` (capability guard, visible probe).

- `vendor/minifb/` (new, ~430 KB) — minifb 0.28.0 source with a minimal patch:
  - `lib.rs`: public `TouchEvent { Down/Motion/Up/Cancel }`, `Window::get_touch_events()`,
    `Window::has_touch()`.
  - `os/posix/wayland.rs`: `WaylandInput` binds `wl_touch` **only when the seat
    capabilities include touch** (learned via `quick_assign` + a roundtrip;
    `get_touch` on a capability-less seat is a fatal protocol error).
  - `os/posix/xi_touch.rs` (new) + `x11.rs`: private `x11rb` connection selects
    XInput2 `XI_TouchBegin/Update/End` (`XIAllDevices`) on the window; polled
    from `get_touch_events()`; does not touch minifb's Xlib loop.
  - macOS/Windows/Redox/Wasm: no-op `get_touch_events()` stubs so the API compiles.
  - `vendor/minifb/README.md` documents how to re-apply the patch on upgrade.
- `Cargo.toml`: `[patch.crates-io] minifb = { path = "vendor/minifb" }`.
- `crates/fm1-live/src/touch.rs`:
  - `CompositorTouch` — `Vec<TouchEvent>` → per-finger `Contact`s (+`seen` flag).
    Unit test `compositor_touch_tracks_each_finger_independently`.
  - `Touch::new()` (raw evdev) flipped to **opt-in**: unset `FM1_TOUCH` → `None`
    (no more `/dev/input` probing or permission notes on every startup);
    `off` disables; `evdev` scans; a node path opens that node.
  - `--touch-probe`: default path opens a **committed** 960×540 window (blue
    field, red dot per live finger — a committed buffer is required for the
    compositor to deliver `wl_touch` at all), prints `seat touch=<bool>` and
    every `Down/Motion/Up`; raw-evdev path kept when `FM1_TOUCH` is set.
- `crates/fm1-live/src/main.rs`:
  - fingers come from `comp_touch.poll(win.get_touch_events())` unless raw evdev
    was explicitly requested; each finger keeps its own grab/velocity.
  - finger grabs now enter `want[]` with per-finger `KeyVel` (two fingers = two
    sounding keys, no chord latch needed).
  - `suppress_pointer` = active contacts OR ≤180 ms after the last one (eats the
    compositor's synthetic shadow pointer — no double notes).
  - first real finger (`seen`) makes an auto-enabled chord-hold release its
    latched keys and disable itself — no env var to set.
- `README-DECK.md`, `scripts/deck-install.sh`: sudo / input-group instructions
  removed; `--touch-probe` is the documented diagnostic.

## Why these files

Touch input path = `minifb` (window/event source) + `touch.rs` (mapping) +
`main.rs` (wiring). The capability guard had to live in minifb's Wayland
backend because it needs the seat's capability event before `get_touch`.
Docs changed because they previously instructed a sudo step that is no longer
needed.

## What was intentionally untouched

- `chord.rs` (fallback semantics unchanged; it now just self-disables),
  `fwm.rs`, `gamepad.rs`, `firmware.rs`.
- Raw evdev parser (`Touch::poll`, Type A/B MT) — still there, still
  unit-tested, just not used by default.
- All pi32v2 workstream files (`fm1-core/fm1-isa/fm1-emu/fm1-soc/fm1-map`) —
  unrelated, kept out of the commits.

## Remaining risks / open items

1. **Inconclusive first probe** — the first `--touch-probe` run showed
   `events: 0` but the probe window never committed a buffer, so it is not
   evidence against `wl_touch`. The fixed probe (this commit) must be re-run
   on the Deck with a visible window. If `seat touch=true` yet still zero
   events, KWin is routing FTS3528 through `zwp_tablet` only and we need a
   tablet-protocol path (out of scope; evdev opt-in remains the workaround).
2. **Deck currently unreachable** (`10.0.0.128` no route) — deploy + on-device
   probe validation pending. The binary is already in the v0.7.0 release
   (`fm1-live-x86_64`, 8.66 MB, 2026-12-24T15:27Z).
3. Pre-existing (not from this ticket): two clippy warnings in
   `main.rs` from T007 (`theme` unused-mut at 2413, `i` unused at 2914) and
   upstream minifb deprecation/lifetime warnings inside `vendor/minifb`.
4. `FM1_PAD_ABSOLUTE=1` and chord-hold interactive validation from T007 still
   owed on-device.
