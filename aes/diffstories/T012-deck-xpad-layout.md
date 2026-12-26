# T012 diffstory — Deck xpad 11-button layout

## What changed
- `crates/fm1-live/src/gamepad.rs`:
  - Added `Layout::{Sdl, Xpad}`, `PadButton`, pure `button_at(layout, n)` and `detect_layout(fd, path)` using `JSIOCGBUTTONS`/`JSIOCGNAME` ioctls with `/sys/class/input/<jsN>/device/name` fallback.
  - `LinuxJs` stores `layout`, `nbuttons`, `name`; `Pad::poll` passes layout to `on_linux_event`.
  - `Pad::probe` prints detected layout/button count/device name ahead of raw events.
  - 3 new unit tests for both layouts and emitted `PadEvent`s.
- `crates/fm1-live/src/main.rs`: startup hint aligns with menu controls (Start, A, X, Y, B/Back, L3, R3).
- `README-DECK.md`: documents the Deck's 11-button xpad layout and SDL 12-button fallback in troubleshooting.
- `aes/`: T012 ticket/verify/review/diffstory, T011 Deck verification update, kanban.

## Why these files
On-device `jstest`/`evtest`/ioctl proved `/dev/input/js0` on the Deck is an 11-button "Microsoft X-Box 360 pad" (Select=6, Start=7, Mode=8, L3=9, R3=10), while the code expected a 12-button SDL pad. This is the direct root cause of "R3 não muda nada" and of Start never opening the firmware menu.

## What was intentionally untouched
All other gamepad axis/knob logic, D-pad hat handling, `FM1_PAD_*` velocity tuning, touch/updater/firmware code, upstream core crates, unrelated uncommitted `pi32v2` files.

## Remaining risks
- Physical button press confirmation on the Deck is still in the user's hands; `--pad-probe` provides raw event evidence if Steam Input changes mapping later.
- Non-xpad 11-button joysticks would be treated as `Xpad`; name check also covers "X-Box 360" devices with other button counts.
