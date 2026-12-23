---
ticket: T001
title: Fork baseline + Deck run + firmware manager MVP
sprint: sprint-01
priority: high
status: in-progress
created: 2026-12-23
---

# T001 — Fork baseline + Deck run + firmware manager MVP

## Context
User wants an FM-1 synthesizer emulator on Steam Deck (SSH: deck@steamdeck). Must support Deck controls (joysticks controlling rotary knobs/buttons) and touchscreen, easy firmware download/switch, and automatic firmware updates. Existing open-source base: joakimeriksson/fm1-emu (MIT).

## Acceptance Criteria
- [ ] fm1-live runs on Steam Deck (SteamOS x86_64) from this fork/build or release binary.
- [ ] Joysticks can turn encoders/knobs (at least SELECT/PRESETS/ALGORITHM/KNOB1-4 and MASTER) without keyboard/mouse.
- [ ] Touchscreen works for keys/buttons/knobs (existing mouse path) and is usable on Deck screen.
- [ ] User can list/download/select firmwares from the existing catalog; switching firmware is a single action.
- [ ] Firmware catalog/packages auto-update (checks on launch; manual refresh; cached locally).

## Scope
**In scope:** Deck input mapping, firmware catalog fetch/cache/update, small UI/CLI affordances, install/run docs for Deck.
**Out of scope:** Rewriting DSP/emulation core, new synth engine, Steamworks integration.

## Dependencies
- ssh access to deck@steamdeck
- network for firmware downloads (GitHub/catalog/firmware sources)

## Rollback
Revert fork commits; use upstream release binary.

## Known Risks
- minifb/winit input on Steam Deck gamepad mode may not expose joystick as standard events.
- Firmware sources are third-party; availability/licensing varies.
- Auto-update needs safe caching and integrity/partial-download handling.
