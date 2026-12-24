# Vendored minifb 0.28.0 — patched for native multi-touch

`[patch.crates-io]` in the workspace `Cargo.toml` redirects `minifb` to this
directory so `fm1-live` can read multi-touch **from the compositor itself**
(no `/dev/input`, no sudo):

- `minifb::TouchEvent` + `Window::get_touch_events()` (public API in `lib.rs`)
- Wayland backend (`src/os/posix/wayland.rs`):
  - `wl_touch` is bound **only when the seat advertises the `touch` capability**
    (`seat.get_touch` on a capability-less seat is a fatal protocol error).
  - events flow through minifb's own event queue; drained in
    `Window::get_touch_events()`.
  - `Window::has_touch()` reports whether the seat can deliver touch.
- X11 backend (`src/os/posix/xi_touch.rs`): a private `x11rb` connection selects
  `XI_TouchBegin/Update/End` (`XIAllDevices`) on the window and is polled from
  `Window::get_touch_events()`; it never touches minifb's Xlib event loop.
- macOS / Windows / Redox / Wasm: no-op stubs (`Vec::new()`).

## Upgrading

To upgrade minifb: replace the source (same version layout), re-apply the
patch hunks above, and re-run `cargo test -p fm1-live` (the
`compositor_touch_tracks_each_finger_independently` test exercises the event
mapping, not the backends — backend behavior is verified on-device with
`fm1-live --touch-probe`).
