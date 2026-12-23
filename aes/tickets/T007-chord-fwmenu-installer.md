---
ticket: T007
title: Chord hold (key latch), firmware menu with favorites, one-click Deck installer
sprint: sprint-01
priority: high
status: in-progress
created: 2026-12-23
updated: 2026-12-23
---

## User ask (original words)

> "quanto ao multi touch se não for possivel a implementação uma tecla enquanto premida só deve ser largada se não for outra premida em simultaneo; os knobs devem ser rodados conforme se rodam os joysticks; deve ser implementado um menu acessivel para escolher manualmente o firmware que queremos podendo ser adicionado nos favoritos; deve haver uma forma simples de instalar nos steam deck bastando o utilizador descarregar e clicar para instalar"

## Decisions

- **Chord hold (key latch)** — when raw multitouch is unavailable (single coalesced
  pointer), keys grabbed during one pointer gesture accumulate into a chord:
  gliding to a new key adds it without releasing the previous one. When the
  pointer goes up with >1 key held, the chord is **latched** (kept sounding)
  instead of collapsing; it releases on the next pointer down or after a
  timeout. Single-key gestures release normally. Native multitouch fingers
  (touch.rs) are independent and never latch.
  - `FM1_CHORD_HOLD=auto|1|0` (default auto: on only when the raw node is
    unavailable on Linux), `FM1_HOLD_MS=N` (default 1200; 0 = until next press).
  - Pure state machine in `chord.rs`, unit-tested.
- **Knobs follow the sticks** — already done (T006): sticks turn the selected
  knob in real time; `FM1_PAD_*` tuning. No new work; the ask is a
  confirmation of the existing behavior.
- **Firmware menu** — a modal overlay in the window (no top tabs, which the
  user dropped): favorites pinned first, then the catalog; filter by typing
  (keyboard) or scrolling; the selected firmware boots on confirm.
  - Open: gamepad **Start**, keyboard **F5**, tap the "FW" footer line.
  - Move: D-pad / Up-Down / wheel / drag. Select: **A** / Enter / tap the row.
    Close: **B** / Esc / Back. Favorite: **X** / `f` / tap the star column
    (persisted in `favorites.json` next to the firmware state).
  - Pure state machine in `fwm.rs` (rows, filter, selection, favorites,
    scroll, hit-testing), unit-tested; the I/O is in `main.rs` + `firmware.rs`.
  - Start (button 9) stops meaning "next firmware"; Back (button 8) keeps
    "prev firmware" outside the menu, and closes it inside.
- **One-click installer** — `scripts/deck-install.sh`: one downloaded file
  (or one .desktop click in Desktop Mode) that installs the prebuilt aarch64
  binary (GitHub release) into `~/sdfm1`, the launcher, a .desktop entry, the
  touch ACL grant (prompted), and prints the 3 Steam clicks for Gaming Mode.
  `README-DECK.md` documents the flow.

## Acceptance Criteria

- [ ] Chord hold: with the pointer, gliding across two keys keeps both down;
      lifting the pointer with 2+ keys latched keeps them sounding; the next
      pointer down (or the FM1_HOLD_MS timeout) releases them. Single-key
      gestures unchanged. Unit tests for the state machine.
- [ ] Firmware menu: opens (Start / F5 / tap), lists favorites first, filter
      works, select reboots into that firmware (the package auto-downloads at
      boot, as today), favorites persist across runs (favorites.json).
- [ ] The stale "tap FW NEXT / NEW" boot message is gone; the banner says how
      the menu is reached.
- [ ] Installer: `bash scripts/deck-install.sh` on the Deck installs
      `~/sdfm1/bin/fm1-live` (aarch64, from the GitHub release), the launcher,
      a .desktop entry, and offers the touch ACL; `README-DECK.md` explains
      the download + click flow and the Steam non-Steam shortcut.
- [ ] Gates: `cargo fmt`, `clippy` 0 errors, `cargo test -p fm1-live` green,
      release build clean; commit + push to the fork.

## Hostile risks

- Latching can surprise desktop mouse users (a drag becomes a chord). Mitigation:
  `auto` = off unless raw touch is unavailable (Deck fallback); `FM1_CHORD_HOLD=1`
  forces on, `0` off.
- The menu blocks knob turning while open — a stick held mid-turn when the
  menu opens: the stick events are ignored while the menu is open; on close the
  pad re-polls, so a still-deflected stick resumes (its accumulator is stale by
  one frame, negligible).
- 528 catalog entries: the filter keeps navigation sane on the Deck (no
  keyboard); favorites + the current firmware surface first.
- Cross-compiled aarch64 binary: the gnu target needs a cross sysroot; the
  musl static target links `libasound` dynamically (glibc) — fine on
  SteamOS (Arch-based, has glibc + ALSA). Verify on-device.
- GitHub release binary = supply chain: the release is on the user's own
  fork; the installer verifies the URL host is github.com and the asset
  name; document that.

## Rollback

- Revert the T007 commit; the binary on the Deck is the previous release.
- `FM1_CHORD_HOLD=0` and not opening the menu restores T006 behavior at
  runtime (no rebuild).

## Verification log

(none yet — in progress)
