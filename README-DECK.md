# FM-1 for Steam Deck

A port of the FM-1 synthesizer emulator to Steam Deck with native Deck controls.

## Features

- **Native Deck controls**: 
  - LB/RB: Cycle left knobs (SELECT, PRESETS, ALGORITHM)
  - L2/R2: Cycle right knobs (KNOB1-4)
  - Left stick: Rotate selected left knob in real-time
  - Right stick: Rotate selected right knob in real-time
  - D-pad: Extra knob nudge

- **Touchscreen**: Multi-touch support with visual knob highlighting
  - If raw multi-touch is unavailable (Deck not in `input` group), chord-hold mode activates
  - Chord mode: glide across keys to accumulate a chord, lift to latching

- **Firmware menu**:
  - Open with Start (btn 9) or F5
  - Navigate with D-pad/Up-Down, mouse wheel, or trackp**ad (vertical drag)**
  - A/Enter: boot selected firmware
  - X: toggle favorite (star)
  - Y/Delete: remove local firmware package
  - Back (btn 8): close menu (keeps previous firmware outside menu)
  - Favorites persist in `~/.local/share/fm1-emu/favorites.json`

- **R3 theme cycling**: Press R3 (btn 11) to cycle panel themes (works also in menu)
  - default, cool-gray, black, orange, black-green, purple, white-blue
  - Note: R3 no longer toggles fine/normal speed (speed is env-tunable via `FM1_PAD_FINE`)

- **Add external firmware**: Use `--fw add <id>` to install firmware from thehub.com
  - Example: `fm1-live --fw add infekted`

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

4. Enable touch input (run once, then reboot):
   ```bash
   sudo ~/sdfm1/scripts/deck-touch-acl.sh
   ```
   Or manually:
   ```bash
   sudo usermod -aG input deck
   ```

### Manual installation

1. Download the prebuilt binary:
   ```bash
   mkdir -p ~/bin
   wget -O ~/bin/fm1-live \
     https://github.com/linuxkafe/fm1-emu/releases/latest/download/fm1-live-aarch64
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
| A (PLAY) | Play note |
| B (REC) | Record WAV |
| X | Save / Toggle favorite (in menu) |
| Y (HOME) | MIDI learn |
| LB/RB | Cycle left knob |
| L2/R2 | Cycle right knob |
| Left stick | Rotate selected left knob |
| Right stick | Rotate selected right knob |
| D-pad | Knob nudge |
| Start | Open firmware menu |
| Back | Previous firmware (outside menu) |
| R3 | Cycle panel theme |
| L3 | Show knob info |

### Keyboard
- `F3`: Record WAV
- `F4`: Open another instance
- `F5`: Open firmware menu
- `Esc`: Quit
- Arrow keys: Knob turn (when window focused)

### Touchscreen
- Tap keys to play
- Drag across keys for glissando
- Press and lift with 2+ keys to latch a chord (if `FM1_CHORD_HOLD` is enabled)

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `FM1_PAD_DEAD` | 0.42 | Stick dead zone |
| `FM1_PAD_SPEED` | 4.0 | Knob clicks/sec at full deflection |
| `FM1_PAD_FINE` | 1.2 | Fine speed multiplier |
| `FM1_PAD_ABSOLUTE` | 0 | Sticks map directly to knob position (0=off, 1=on) |
| `FM1_CHORD_HOLD` | auto | Chord hold mode (0=off, 1=on, auto=detect) |
| `FM1_HOLD_MS` | 1200 | Chord timeout in milliseconds |

## Building for Deck

```bash
# Install cross-compile toolchain
sudo apt install gcc-aarch64-linux-gnu musl-tools

# Add Rust target
rustup target add aarch64-unknown-linux-musl

# Build
cargo build --release --target aarch64-linux-musl
```

## Troubleshooting

### Touch not working in Gaming Mode
The Deck needs to be in the `input` group for raw multitouch. Run:
```bash
sudo usermod -aG input deck
```
Then reboot.

### No keyboard shortcuts working
Make sure the window is focused. You may need to click in the window first.

### Firmware downloads fail
Ensure you have an active internet connection. Firmwares are cached in `~/.local/share/fm1-emu/firmwares/`.