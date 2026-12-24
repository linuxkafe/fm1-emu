# T008 review — hostile pass over the native multi-touch implementation

Reviewer stance: adversarial. Verdicts per finding: **SUPORTADA** (evidence in
repo/device), **NÃO-SUPORTADA** (evidence contradicts), **NÃO-VERIFICÁVEL**
(needs an experiment we could not run yet).

## Findings

### F1 — Protocol safety: `wl_touch` bound without capability check
**SUPORTADA (fixed).** `wl_seat.get_touch` on a seat lacking `touch` is a fatal
protocol error; `a2e320e` reads `wl_seat.capabilities` (roundtrip) and binds
`wl_touch` only when the bit is set. Non-Linux and X11 backends are unaffected.
Evidence: `vendor/minifb/src/os/posix/wayland.rs` (`touch_capable`), the Deck's
`wayland-info` dump (`capabilities: pointer keyboard touch`).

### F2 — "No sudo ever" claim
**SUPORTADA end-to-end (resolved 2026-12-24).** The touch data path is fully
inside the display server's protocol surface (wl_touch / XInput2), which needs
no device files. The deciding experiment ran on the Deck (`a2e320e` build,
desktop session, regular `deck` user, no sudo/ACL anywhere): the probe printed
`seat touch=true` and then a real event sequence —

```
touch: Down { id: 0, x: 440.53125, y: 360.40234 }
touch: Down { id: 1, x: 248.67969, y: 220.57813 }   ← two fingers simultaneously
touch: Motion { id: 0, x: 440.53125, y: 359.40625 } … (glide, ~1px/step)
touch: Up { id: 0 }
touch: Up { id: 1 }
```

— i.e. KWin *does* route the FTS3528 through `wl_touch` (the earlier
`events: 0` run was the uncommitted probe window, exactly as diagnosed; the
`zwp_tablet` tablet-only contingency did not materialize and T009 is
cancelled). Raw evdev opt-in (`FM1_TOUCH=evdev`) remains as a documented
workaround for exotic configurations.

### F3 — Double notes from the compositor's synthetic pointer
**SUPORTADA.** `suppress_pointer` covers active contacts + a 180 ms cooldown
after the last one, so the synthetic shadow pointer cannot re-trigger a note;
`mouse`/`pressed` are disabled in that window (`main.rs`).
Residual risk: using the mouse within 180 ms of lifting a finger feels lagged
— acceptable trade-off, documented in the diffstory.

### F4 — Vendoring minifb (supply-chain / upgrade friction)
**SUPORTADA as managed debt.** Only 0.28.0 source + ~60 lines of patch;
`vendor/minifb/README.md` documents the re-apply procedure; the `[patch]`
section is workspace-local (plugin crate unaffected, it has its own workspace).
Debt: every upstream minifb upgrade needs a manual re-apply — recorded here,
no ticket yet (would be created if a minifb 0.29/1.x upgrade is planned).

### F5 — Raw-evdev regression risk
**SUPORTADA.** `Touch::poll` and the Type A/B parsers are untouched; the unit
tests still pass (77/77). The only behavior change is the default:
`FM1_TOUCH` unset now means "compositor", not "scan /dev/input". Anyone who
relied on the default scan must set `FM1_TOUCH=evdev` — documented in
`README-DECK.md`.

### F6 — Probe UX
**SUPORTADA.** `--touch-probe` now opens a committed, visible window with per-
finger red dots and prints `seat touch=<bool>` — a self-contained diagnostic
that answers F2's question in one command.

## What I would NOT accept

- Binding `wl_touch` unconditionally on any seat (F1 regression) — the guard
  is mandatory; CI on a mouse-only box must not crash minifb at window open.
- Leaving the probe uncommitted (buffer never attached) — that silently
  invalidates any "zero events" reading.

## Verdict

Approve with conditions: (1) re-run `--touch-probe` on the Deck and record the
result in `aes/verification/T008-verify.md`; (2) if F2 fails, open T009 for a
`zwp_tablet`/tablet fallback or keep evdev opt-in as the documented path.
