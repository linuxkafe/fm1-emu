---
ticket: T010
title: Automatic app self-update (check release, download, swap, restart)
sprint: sprint-02
priority: high
status: pending
created: 2026-12-24
updated: 2026-12-24
---

## User ask (original words)

> "a aplicação tb deve atualizar-se automaticamente"

## Context

The brief (T001) already promised "auto-updates" — that was the firmware
catalog. Now the **application binary itself** must keep current: when a new
`fm1-emu` release exists on the fork, an app running on the Deck (or any box)
should detect it, download the new `fm1-live-<arch>` asset, swap the running
binary in place, and restart — with no manual download, no sudo.

## Acceptance Criteria

- [ ] `fm1-live` checks for a newer release on startup (background, non-blocking,
      one check per launch; skipped with `--no-auto-update` / `FM1_AUTO_UPDATE=0`).
- [ ] Newer release found → app notifies "updating to vX…", downloads the
      arch-matched asset, verifies it, swaps it atomically (rename over the
      running exe), backs up the previous binary, and **restarts** into the
      new version with the same arguments.
- [ ] No newer release → nothing happens (no churn, no download).
- [ ] Failure (network, disk, read-only install) → visible notify, app keeps
      running normally; retry on next launch. Never crash.
- [ ] `--check-update` reports the outcome headlessly (exit 0 = up to date,
      exit 2 = update available, exit 1 = error) — testable on the Deck.
- [ ] `--update-now` forces download+swap+exit even at the latest version's
      asset (manual re-pull).
- [ ] Hermetic tests: version comparison, tag-from-URL parsing, and an e2e
      update against a **local** HTTP server (no GitHub, no network) proving
      the swap of a fake binary.
- [ ] Dev builds never downgrade: only strictly-newer semver tags trigger.
- [ ] Docs: README-DECK + USAGE banner list the new flags/env vars.

## Decisions (see T010-plan.md for the hostile analysis)

- GitHub **redirect trick** (`/releases/latest` → `/releases/tag/vX.Y.Z`)
  instead of the API: no JSON parsing, no rate limits, one curl call.
- Asset URL layout is fixed by our release process:
  `<base>/releases/download/<tag>/fm1-live-<arch>` (arch = `x86_64`/`aarch64`).
- Swap target = `/proc/self/exe` (or `FM1_UPDATE_TARGET` for tests); previous
  binary kept as `<exe>.prev`.
- Restart via the existing `restart(&args)` exec path (F4's mechanism).

## Rollback
- `FM1_UPDATE_TARGET` can point anywhere; reverting the ticket's commits is
  clean (new file `updater.rs` + main.rs wiring + tests + docs).
- A broken new binary: `<exe>.prev` remains; the launcher can exec it.
