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
| Compositor probe (on-device, interactive) | **PENDING** | first probe run printed `events: 0` — but that build's probe window never committed a buffer (a committed surface is required for `wl_touch` delivery), so the result is inconclusive, not a failure. Fixed in `a2e320e`; re-test owed (Deck was offline at last check). |
| Multi-finger playback (on-device) | **PENDING** | requires the interactive probe above; unit-level coverage exists (`CompositorTouch` test) |

## Pre-existing vs introduced

- `main.rs` `theme` (unused mut, 2413) and `i` (unused var, 2914): introduced by
  T007's theme-cycling commit, **pre-existing** to T008 — reported, not blocked.
- minifb deprecation/lifetime warnings: upstream code, **pre-existing**.
- Nothing new introduced by T008's diff.

## Rollback readiness

- `FM1_TOUCH=evdev` (or a node path) re-enables the raw path (with the one-time
  ACL grant) — legacy behavior still unit-tested.
- Reverting `8bf9bf5`+`a2e320e` restores stock minifb and evdev-default touch.

## Conclusion

**Code-side: verified.** On-device: capability confirmed, launch confirmed,
zero-event first probe explained (uncommitted probe window) and fixed — the
re-test is the only open item, blocked on Deck availability.
