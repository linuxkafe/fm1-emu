# T007 diffstory — Chord-hold, firmware menu, R3 theme cycling, icon + installer

## What changed

- `crates/fm1-live/src/chord.rs` (new)
  - Chord state machine for single-pointer multi-key latching (chord-hold).
  - API: `new(enabled)`, `set_enabled`, `down(k)`, `glide(k)`, `up(now)`, `tick(now, hold)`, `held()`, `release_all()`, `is_empty()`.
  - When enabled (`FM1_CHORD_HOLD=1` or auto when multitouch unavailable), keys grabbed in one pointer gesture accumulate; lifting with >1 key latches, keeps sounding; released by next press or `FM1_HOLD_MS` timeout (default 1200ms, 0 = wait forever).
  - Unit tests: 6 tests covering lone key release, chord latching, timeout release, zero-hold mode, disabled mode, menu reset.

- `crates/fm1-live/src/fwm.rs` (new)
  - Firmware menu state machine with favorites ordering, current running marker, cloud download indicator.
  - API: `new(entries, local, favs, current)`, `rows()`, `sel()`, `top()`, `filter()`, `favs()`, `move_sel()`, `page()`, `toggle_fav()`, `tap()`.
  - Favorites pinned first, current marked "(running)", cloud entries marked "(cloud)".
  - Filtering is case-blind on id or name.
  - Unit tests: 8 tests covering ordering, favorites toggle, selection wrap, tap hit-test.

- `crates/fm1-live/src/firmware.rs`
  - `local_firmwares()` — returns sorted list of firmware ids with `.fwsc` files on disk.
  - `load_favorites()`. `save_favorites()` — persist starred ids in `favorites.json` (same tiny-JSON style as `state.json`).

- `crates/fm1-live/src/gamepad.rs`
  - `PadEvent::NextTheme` — R3 (btn 11) cycles panel theme.
  - Button 9 (Start) now opens the firmware menu (was Firmware(+1)); button 8 (Back) outside menu switches to prev firmware (unchanged).

- `crates/fm1-live/src/main.rs`
  - `mod chord; mod fwm;` added.
  - **Theme cycling:** R3 cycles `theme_idx` into `panel::THEMES`; `theme` reference updated and `notify` shows the name.
  - **Firmware menu state:** `menu_open`, `fw_menu: Option<fwMenu>`, initialized on Start/F5 press.
  - **Chord wiring:** `chord.down()`/`chord.glide()` in mouse/touch down/glide; `chord.up()` on pointer release; `chord.tick()` per frame for timeout; `chord.held()` feeds into `want` array.
  - **Menu input routing:** Gamepad events route to menu when open (Start→select, Back/B→close, A→select, X→toggle fav, D-pad→move). Keyboard: F5→toggle, Up/Down→move, Enter→select, Esc→close.
  - **Menu render:** `panel::draw_fw_menu()` draws semi-transparent backdrop, title, rows with ★/☆ markers and (running)/(cloud) tags.
  - **Boot message:** Updated to mention firmware menu controls.

- `crates/fm1-live/src/panel.rs`
  - `draw_fw_menu()` — renders the firmware selection overlay (menu backdrop, title, rows, selection highlight).

- `share/fm1-icon.png`, `share/fm1-banner.png` (generated)
  - App icon (512×512) and Steam Deck banner (1280×720), generated via `scripts/make-art.py`.

- `crates/fm1-live/build.rs` (new)
  - Converts PNG icon to ARGB u64 array via `scripts/png2argb.py` at build time.
  - On Linux, `Icon::Buffer` (X11) via `win.set_icon()`.

- `scripts/deck-install.sh` (new)
  - One-click installer: downloads prebuilt aarch64 binary, creates launcher, sets up Steam shortcut, prints instructions.

- `README-DECK.md` (new)
  - Complete Deck usage documentation: controls, installation, troubleshooting.

## Why these files

- **Chord-hold**: When raw multitouch is unavailable (Deck not in `input` group), single-pointer fallback that lets the user play chords by gliding across keys.
- **Firmware menu**: Manual firmware selection with favorites — essential for users who want to choose between installed firmwares.
- **R3 theme cycling**: Quick visual customization without restarting. Replaces the fine/normal speed toggle (speed is still `FM1_PAD_FINE` tunable).
- **Icon + installer**: Steam Deck needs a recognizable app icon for the launcher; the installer makes it one-click for users.

## What was intentionally untouched

- The existing `Firmware(-1/+1)` gamepad button assignments outside the menu (Back/Start for cycle).
- The fine/normal speed toggle behavior (removed from R3, kept via `FM1_PAD_FINE` env var).
- The pre-existing pi32v2 workstream (left uncommitted in `fm1-core/`, `fm1-isa/`, etc.).

## Remaining risks / Follow-up

- R3 no longer toggles fine/normal speed; users need `FM1_PAD_FINE` if they want speed control.
- The aarch64 binary needs to be built and uploaded to GitHub releases for the installer to work.
- On-device validation pending user's Gaming Mode test.
- Cross-compile for aarch64-musl: if musl linker unavailable, use x86_64 Docker cross-compile.