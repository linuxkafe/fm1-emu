# T006 diffstory — Deck display fit, selected-knob marker, gentler joysticks, multitouch

## What changed

- `main.rs`
  - **Blit fix (root cause of the clipped panel):** the panel is now blitted at the
    *window's* own size (`win.get_size()`), on every platform. minifb's `ScaleMode::UpperLeft`
    copies only the top-left `dst×dst` of a buffer that is too big for the window, so a 1280×820
    panel in a smaller window was literally cut off. The panel is scaled into the window with
    letterbox bars instead.
  - **Deck window:** a Steam Deck (DMI `Jupiter`/`Steam Deck`, or `SteamDeck`/`SteamOS`/
    `GAMESCOPE_WAYLAND_DISPLAY`) gets a borderless window for the whole screen; elsewhere a normal
    decorated window; `FM1_FULLSCREEN=1` makes it borderless anywhere.
  - **Selected-knob marker:** the stick's chosen knob (`gamepad` selection) is passed to
    `panel::State` as `selected_left`/`selected_right` and drawn as a ring.
  - **Multitouch wired into the loop:** each evdev finger is an independent pointer (its own grab,
    glissando/aftertouch, and knob-drag, exactly like the mouse). While any finger is live, that
    finger's shadow on the X11/minifb pointer is ignored so a touch never double-triggers.
  - `--touch-probe`: print where raw touches land (a mapping diagnostic), then stop.
  - Removed the dead `spawn_instance` (its `UiNewInstance` trigger was dropped in T003; layering =
    separate processes).
- `fit.rs` — `start()` now takes `decorated` and leaves room for the frame/title bar only when the
  window has them; `screen()` exposes the landscape screen. New unit tests: a small window gets the
  whole panel (no crop) and the pointer maps back to where it touched.
- `panel.rs` — `State` gained `selected_left`/`selected_right`; `Drawn::changed` includes the
  selections in its hash so a selection move forces a redraw. New test: a selection change redraws.
- `gamepad.rs` — the stick's dead zone + click speed are read once at start, overridable without a
  rebuild: `FM1_PAD_DEAD` (0.42), `FM1_PAD_SPEED` (4.0), `FM1_PAD_FINE` (1.2), cubic response.
  `selected_left_enc()`/`selected_right_enc()` return the *panel* ENCS index (the knob's on-screen
  position) so the ring lands on the right knob; the knob tables carry both the matrix-encoder id
  (what `Action::Enc` wants) and the panel index (what the highlight wants) — they differ.
- `touch.rs` (new) — reads the direct-touch node straight from evdev (MT Type B slots + tracking
  ids), maps raw (portrait) axes to the landscape screen with a rotation, and hands the loop every
  active finger. The parse/rotation is pure and unit-tested; the I/O is Linux-gated. When the node
  can't be read it says what to grant.
- `scripts/deck-touch-acl.sh` (new) — the one-time `sudo` grant so the `deck` user can read the
  touch node, plus a udev rule so it survives reboots.
- `docs/environment.md` — the new `FM1_*` variables (Deck/window section).
- `main.rs` test `fw_says_why_it_finds_no_firmware` — made hermetic (isolated `FM1_DATA_DIR` + a
  pre-placed package) so the suite no longer hits the network or the user's real home dir.

## Why these files

The crop was a rendering bug in `main.rs`'s blit + `fit.rs`'s sizing; the marker is a panel state +
gamepad selection; the joysticks are the `gamepad` tuning; multitouch is a new input source that
must feed the existing pointer loop without double-firing.

## What was intentionally untouched

- The DSP/emulation core, firmware manager semantics, and the remote/MIDI paths.
- minifb itself (a dependency) — we work around its single-pointer limit by reading evdev directly.
- The single-pointer mouse path: it still works on every platform; the raw-touch path just takes
  precedence while a finger is down.

## Remaining risks

- The FTS3528's native axes may need a one-off `FM1_TOUCH_ROT` tweak per Deck; `--touch-probe`
  shows where touches land and `FM1_TOUCH` can pin a specific node.
- The evdev grant may not persist across reboots unless the udev rule (from the script) is applied;
  the app prints the hint when the node is unreadable.
- Whether gamescope holds an exclusive grab on the node in Gaming Mode is unknown; if it does, the
  raw read yields nothing and the single-pointer fallback remains.
