# FM-1 for Steam Deck

A port of the FM-1 synthesizer emulator to Steam Deck with native Deck controls.

## Features

- **Native Deck controls**: 
  - LB/RB: Cycle left knobs (SELECT, PRESETS, ALGORITHM)
  - L2/R2: Cycle right knobs (KNOB1-4)
  - Left stick: Rotate selected left knob in real-time
  - Right stick: Rotate selected right knob in real-time
  - D-pad: Extra knob nudge

- **Touchscreen**: Native multi-touch via the compositor (Wayland `wl_touch` / X11 XInput2) — works without sudo or `input` group, survives OS updates
  - Every finger has its own independent key/knob grab
  - Chord-hold fallback activates automatically until compositor touch is detected (or force with `FM1_CHORD_HOLD=1`)

- **Firmware menu** (large, high-contrast overlay covering most of the panel):
  - Open with Start or F5
  - Navigate with D-pad/Up-Down, mouse wheel, or right trackpad (vertical drag)
  - A/Enter: boot selected firmware (downloads it on demand from upstream or the Firmware Hub)
  - X: toggle favorite (star) — also by tapping a row's star column
  - Y: remove local firmware package
  - Delete: clear the search; Backspace: remove the last search character
  - Back: close menu (keeps previous firmware outside menu)
  - **Search**: type letters/digits/space/-/_/. on a keyboard, or tap the on-screen
    touch keyboard at the bottom of the menu (A–Z, 0–9, -_., BKSP, CLR).
    The list filters live (id or name, case-blind); typing `x`/`y` while searching
    filters instead of running the favorite/remove shortcuts.
  - Favorites persist in `~/.local/share/fm1-emu/favorites.json`
  - Lists both upstream firmwares and hub-only firmwares (marked `(hub)` in `--fw list`)

- **Button LED anti-flicker**: the GUI smooths the firmware's LED duty fractions
  (~150 ms EMA); a dim LED's pulse train wobble no longer reads as flicker, while
  a real on/off change still lands on the next frame. Emulation timing is untouched.

- **R3 theme cycling**: Press R3 to cycle panel themes (works also in menu)
  - default, cool-gray, black, orange, black-green, purple, white-blue
  - L3 toggles knob speed between FINE and NORMAL while running; `FM1_PAD_*` env vars tune it at start

- **Add external firmware**: Use `--fw add <id>` to install any firmware from the Firmware Hub catalogue
  - Example: `fm1-live --fw add infekt` (alias `infekted` also works)
  - Hub-only firmwares also appear in the firmware menu and can be booted directly

- **One-click installer**: Run `scripts/deck-install.sh` to install

- **Recording**: F3 records WAV to Music/fm1-emu folder

## Installation

### One-click installer (recommended)

1. Download the installer:
   ```bash
   wget https://github.com/linuxkafe/fm1-emu/raw/master/scripts/deck-install.sh
   ```

2. Run it:
   ```bash
   sh deck-install.sh
   ```

3. Add FM-1 to Steam (Steam → Library → Add a Non-Steam Game)

No sudo, group membership, or ACLs are needed for touch. The app receives all fingers
through the compositor's native touch protocol.

### Manual installation

1. Download the prebuilt binary:
   ```bash
   mkdir -p ~/bin
   wget -O ~/bin/fm1-live \
     https://github.com/linuxkafe/fm1-emu/releases/latest/download/fm1-live-x86_64
   chmod +x ~/bin/fm1-live
   ```

2. Run directly:
   ```bash
   fm1-live --fw felucca
   ```

## Controls

### Gamepad
| Button | Action |
|--------|--------|
| A (PLAY) | Play note / Boot selected firmware (in menu) |
| B (REC) | Record WAV / Close firmware menu |
| X | Save / Toggle favorite (in menu) |
| Y (HOME) | MIDI learn / Remove local firmware package (in menu) |
| LB/RB | Cycle left knob |
| L2/R2 | Cycle right knob |
| Left stick | Rotate selected left knob (speed follows deflection; L3 toggles FINE/NORMAL) |
| Right stick | Rotate selected right knob |
| D-pad | Knob nudge / Navigate firmware menu |
| Start | Open/close firmware menu |
| Back | Previous firmware / Close firmware menu |
| R3 | Cycle panel theme |
| L3 | Toggle FINE/NORMAL knob speed |

### Keyboard
- `F3`: Record WAV
- `F4`: Open another instance
- `F5`: Open firmware menu
- `Esc`: Quit
- Arrow keys: Knob turn (when window focused)

### Touchscreen
- Multi-touch: each finger plays its own key or turns its own knob
- Drag across keys for glissando / aftertouch
- If compositor touch is unavailable, chord-hold latches 2+ key glides until the next press or `FM1_HOLD_MS`
- Diagnostics: `fm1-live --touch-probe` (opens a small window and prints native touch events, no sudo)

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `FM1_PAD_DEAD` | 0.42 | Stick dead zone |
| `FM1_PAD_SPEED` | 4.0 | Knob clicks/sec at full deflection |
| `FM1_PAD_FINE` | 1.2 | Fine speed multiplier |
| `FM1_PAD_ABSOLUTE` | 0 | Stick X maps directly to selected knob rotation (-48..+48 clicks; center = neutral) |
| `FM1_CHORD_HOLD` | auto | Chord hold mode (0=off, 1=on, auto=until native touch arrives) |
| `FM1_HOLD_MS` | 1200 | Chord timeout in milliseconds |
| `FM1_TOUCH` | unset | Native compositor touch by default; `off` disables, `evdev` or `/dev/input/eventN` forces raw evdev (may need sudo) |
| `FM1_AUTO_UPDATE` | unset | `0` disables the background self-update check |
| `FM1_UPDATE_BASE` | github.com/linuxkafe/fm1-emu | Release base URL for the self-update check (test override) |
| `FM1_UPDATE_TARGET` | `/proc/self/exe` | Binary path replaced by the self-update (test override) |

## Building for Deck

The Steam Deck is x86_64 (AMD Zen 2), so build natively on the Deck (or target
`x86_64-unknown-linux-gnu`). No ARM cross-compile is needed:

```bash
cargo build --release -p fm1-live
```

## Auto-update

The app checks for a new `fm1-emu` release at startup (non-blocking, once per
launch). When a newer version exists:

- In desktop mode: downloads the new binary, installs it atomically, and restarts into it.
- Headless: skipped (protects CI/e2e from network side effects).

Disable with `FM1_AUTO_UPDATE=0` or `--no-auto-update`. Rollback: the previous
binary is kept at `<exe>.prev`; re-run the old binary to revert.

Manual checks:
- `fm1-live --check-update`: exit 0=up-to-date, 2=new version available, 1=error.
- `fm1-live --update-now`: force download+install (restart manually to run it).

### Firmware auto-update
The upstream and Firmware Hub catalogues refresh in the background (every 6 hours).
Each installed package records its version in `<id>.ver` next to `<id>.fwsc`; when the
catalogue advertises a newer version, the package is re-downloaded on next boot
(keeping the old file if the download fails). Cached packages without a `.ver`
sidecar are left alone on the first upgrade.

## Troubleshooting

### A gamepad button does nothing (e.g. R3 does not change theme)
The Deck's built-in controls appear as a virtual "Microsoft X-Box 360 pad" with 11 buttons
(Select=6, Start=7, L3=9, R3=10; L2/R2 are axes 2/5). `fm1-live` detects this layout and
also supports standard 12-button Steam Input pads (Select=8, Start=9, L3=10, R3=11).
Run `fm1-live --pad-probe` and press R3, L3, Start and Back to see the detected layout and raw
`button N` events.

### Touch not working in Gaming Mode
By default touch comes from the compositor, with no special permissions. Check what arrives at the window:
```bash
fm1-live --touch-probe
```
If no events appear (e.g. a compositor that does not forward touch), raw evdev can be forced with
`FM1_TOUCH=evdev` (or a specific `/dev/input/eventN`), which typically needs a one-time
`sudo ~/sdfm1/scripts/deck-touch-acl.sh` or `sudo usermod -aG input deck` + re-login.

### No keyboard shortcuts working
Make sure the window is focused. You may need to click in the window first.

### Firmware downloads fail
Ensure you have an active internet connection. Firmwares are cached in `~/.local/share/fm1-emu/firmwares/`.