---
ticket: T011
title: AES audit of pending Deck items — firmware menu mapping, firmware auto-update, --update-now, pad-probe
sprint: sprint-02
priority: high
status: done
created: 2026-12-26
---

# T011 — Pending items audit (Deck)

## User ask (original words)
> "verifica se as pendencias foram todas resolvidas com todo o rigor AES e instala a nova versão no Deck"

Preceding reports:
> "não muda nada ao carregar em R3"
> "o nome do firmware ... não está a atualizar e fica sempre como felucca"
> "os knobs devem acompanhar a velocidade conforme se roda os joysticks"

## Acceptance Criteria
- [x] Deck gamepad can open/use the firmware menu (Start opens, A boots, B/Back closes, X favorites, Y removes) — matches README-DECK.
- [x] Installed firmware packages auto-update when catalogue/hub version increases, with graceful fallback on download failure.
- [x] `--update-now` forces download+swap even at the current version and never loops on restart.
- [x] `--pad-probe` exists to report raw `/dev/input/js*` button numbers (R3 diagnosis under Steam Input).
- [x] Hermetic local-HTTP e2e tests for self-update (check, apply, `.prev` backup, forced re-pull) and unit test for firmware version sidecar.
- [x] README-DECK updated for gamepad controls, L3 speed toggle, `--pad-probe` and firmware auto-update.
- [x] On-device install (2026-12-26, deck@steamdeck: `--version` = `3cb8a421e-dirty`, `--check-update` up to date).
- [x] R3 button-number root cause established on device via `jstest`/`evtest`: Deck pad has 11 buttons (R3=10, L3=9, Start=7, Select=6); fixed in T012.

## Scope
**In scope:** code paths listed above, docs, AES records, release asset.
**Out of scope:** upstream `fm1-emu` core, Flatpak full build, Steam Input configuration on the Deck.

## Dependencies
- Deck reachable over SSH (currently offline).

## Rollback
Revert commits of T011; new sidecar `<id>.ver` files are inert without this code.
