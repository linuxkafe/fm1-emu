# T011 — Hostile analysis & solution

## INSIGHTS CONSULTED
None (shadow docs absent in this checkout); evidence from `crates/fm1-live/src/{gamepad.rs,main.rs,firmware.rs,updater.rs}`, `README-DECK.md`, `aes/tickets/T010-auto-update.md`.

## CRITIC PHASE (find problems only)

**FAILURE MODE 1 — Firmware menu unreachable from the Deck gamepad.**
Mechanism: `gamepad.rs` emits `PadEvent::Firmware(±1)` for Back/Start and never `Menu`. `main.rs` sets `menu_open = true` only on keyboard `Key::F5`. In the menu-open branch, `Action::Key` matches ids `9, 8|1, 2, 3`, but `gamepad.rs` maps buttons 0..3 to matrix ids `12, 13, 9, 8`: A and B do nothing in the menu, X boots and Y closes, and favorites/remove are unreachable. Consequence: the user's firmware choice never changes from the Deck, so title/`state.json` stays `felucca`, matching "o nome do firmware ... fica sempre como felucca".

**FAILURE MODE 2 — `--update-now` is a no-op at the current version and loops otherwise.**
Mechanism: `main.rs` calls `updater::check()` which returns `Ok(None)` when `is_newer(tag, version)` is false, so forced re-pull never runs; when a newer tag exists, `restart(&args)` re-execs with `--update-now` forever. Violates T010 AC and README.

**FAILURE MODE 3 — Installed firmware packages never auto-update.**
Mechanism: `firmware.rs::ensure_firmware` and `install_external` return early when `p.exists()`; catalogue/hub version bumps are ignored. Violates the original "auto-update de firmwares instalados".

**FAILURE MODE 4 — R3 report cannot be falsified without on-device evidence.**
Mechanism: `7dbf56d` fixed `base` redraw and `theme_idx` hashing, but we never obtained `--pad-probe`/debug output for button 11 under Steam Input, and Deck SSH returns `No route to host`. Claiming R3 resolved would be NÃO-VERIFICÁVEL.

**ASSUMPTION**
"link com o nome setup" refers to the Deck launcher/shortcut and visible firmware name. If false, the menu fix still resolves the concrete code mismatch found in FM1.

## IMPLEMENTOR PHASE
- FM1 → `PadEvent::Menu` on Start (btn 9), match actual matrix ids (12=A boot, 13=B close, 9=X fav, 8=Y remove), Back/Start close menu, shared `build_fw_menu()`.
- FM2 → `--update-now` uses `latest_tag()` + `apply()`, exits 0 without re-exec.
- FM3 → `<id>.ver` sidecar + pure `needs_firmware_update()`; one-time migration leaves existing packages alone; download failure keeps installed package.
- FM4 → `gamepad::Pad::probe(12)` + `--pad-probe`; declare R3 on-device status honestly as pending until Deck is online.

## SOLUTION PROPOSAL
Surgical edits to `gamepad.rs`, `main.rs`, `firmware.rs`, `README-DECK.md`, plus `tests/self_update_e2e.rs` and AES records. No new dependencies; no upstream core files touched.
