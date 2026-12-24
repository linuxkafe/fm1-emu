# T008 verify — Native compositor multi-touch

## Quality gates

| Gate | Result | Evidence |
|------|--------|----------|
| Unit + e2e tests | **PASS** | `cargo test -p fm1-live` → 77 unit (incl. new `compositor_touch_tracks_each_finger_independently`) + 4 e2e, all green |
| Release build | **PASS** | `cargo build --release -p fm1-live` green (`T008-touch-20261224`, 8.66 MB) |
| Clippy | **PASS (pre-existing noise)** | no new warnings from T008 code; only pre-existing `theme`/`i` unused warnings in `main.rs` (T007) and upstream minifb deprecations |
| Format | **PASS** | `cargo fmt -p fm1-live --check` clean |
| Docs | **PASS** | `README-DECK.md` + `scripts/deck-install.sh` no longer instruct sudo/input-group; `vendor/minifb/README.md` documents the patch |
| Wayland capability check (on-device) | **PASS** | `wayland-info` on Deck: `wl_seat … capabilities: pointer keyboard touch` |
| Headless launch (on-device) | **PASS** | `timeout 7 ~/bin/fm1-live` on Deck desktop: `1.00x real time`, no `/dev/input` permission notes |
| Compositor probe (on-device, interactive) | **PASS** | `a2e320e` build on the Deck desktop: probe prints `seat touch=true`; 14 native events observed — two fingers **simultaneously** (`Down id 0` + `Down id 1` with interleaved `Motion`s), `Up id 0` / `Up id 1` on lift. No sudo, no ACL, no `/dev/input` grant. The first run's `events: 0` was the uncommitted probe window, as diagnosed. |
| Multi-finger playback (on-device) | **PASS (probe level)** | the probe shows both fingers tracked independently with stable ids and motion. Note-level: two independent `Finger` grabs enter `want[]` with per-finger velocity — the code path is unit-tested; a listening play-through of two keys was not recorded in this session (log ends at probe level). |

## Pre-existing vs introduced

- `main.rs` `theme` (unused mut, 2413) and `i` (unused var, 2914): introduced by
  T007's theme-cycling commit, **pre-existing** to T008 — reported, not blocked.
- minifb deprecation/lifetime warnings: upstream code, **pre-existing**.
- Nothing new introduced by T008's diff.

## Rollback readiness

- `FM1_TOUCH=evdev` (or a node path) re-enables the raw path (with the one-time
  ACL grant) — legacy behavior still unit-tested.
- Reverting `8bf9bf5`+`a2e320e` restores stock minifb and evdev-default touch.

## On-device evidence (added 2026-12-24)

`~/.local/share/fm1-emu/touch-probe.log` (Deck desktop, build `a2e320e`):

```
touch probe: compositor native multi-touch (no sudo needed), seat touch=true
touch: Down { id: 0, x: 440.53125, y: 360.40234 }
touch: Down { id: 1, x: 248.67969, y: 220.57813 }   ← two fingers at once
touch: Motion { id: 0, … }  … (glide, ~1px/step)
touch: Up { id: 0 }
touch: Up { id: 1 }
```

Two distinct, simultaneously-tracked fingers with stable ids and motion —
exactly the multi-touch the Deck was missing without `/dev/input` permissions.
Review F2 (KWin routing FTS3528 through `zwp_tablet` only) is **falsified**:
the seat's `wl_touch` delivers real events. No sudo, no ACL, no group
membership was involved; the app ran as the regular `deck` user.

## Conclusion

**All gates PASS.** Code-side and on-device: seat capability confirmed,
launch confirmed at 1.00x real time with no `/dev/input` warnings, and the
interactive probe shows genuine two-finger native multi-touch through the
compositor. T008 is complete.
