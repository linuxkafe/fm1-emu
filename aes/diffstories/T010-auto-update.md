# T010 diffstory — Automatic app self-update

## What changed

Commits: `f010840` (base) + `3fee2bf` (flag).

- `crates/fm1-live/src/updater.rs` (new, ~170 lines)
  - `latest_tag()` — one curl follow-redirect to `<repo>/releases/latest`, parse the
    final `/tag/<vX.Y.Z>` path segment. No JSON, no API rate limit.
  - `is_newer(tag, current)` — numeric semver triple compare (v0.10.0 > v0.9.99);
    same version is not newer; older versions never trigger.
  - `asset_url(tag)` — `{base}/releases/download/{tag}/fm1-live-{arch}` with arch
    from `std::env::consts::ARCH` (x86_64/aarch64; anything else → error).
  - `apply(url, target)` — download via `firmware::download` (now `pub`), verify
    ELF magic + minimum size, back up the current binary to `<target>.prev`,
    `rename` the new file over `<target>` (atomic on Linux: the running process
    keeps the old inode; the next `exec` loads the new file).
  - `target()` — `FM1_UPDATE_TARGET` env (test override) or `/proc/self/exe`.
  - Unit tests: tag parsing, semver comparison (incl. numeric edge cases),
    asset URL arch mapping.
- `crates/fm1-live/src/main.rs`:
  - New `Opts` fields: `check_update`, `update_now`, `no_auto_update`.
  - `--check-update`: synchronous, exit 0=up-to-date / 2=new available / 1=error.
  - `--update-now`: forces download+swap+restart via the existing `restart()` exec.
  - Background thread (desktop mode only, not headless, not when
    `FM1_AUTO_UPDATE=0` or `--no-auto-update`): `updater::check()` → on success
    with a newer tag, `apply()` over `/proc/self/exe` and `restart(&args)` into
    the new binary with the same flags; on failure, a visible note and the run
    continues normally.
- `crates/fm1-live/src/firmware.rs`: `download()` is now `pub` (was private) so
  the updater can reuse the curl/wget helper.
- `README-DECK.md`: "Auto-update" section (what happens, how to disable,
  rollback via `.prev`, `--check-update`/`--update-now`).
- `Cargo.toml`/`Cargo.lock`: no new dependencies — the updater uses the same
  curl/wget download helper as the firmware manager.

## Why these files

The update path is entirely local: one curl (the redirect trick), one rename.
The swap target is `/proc/self/exe` (or a test override) — no install helper,
no setuid, no service. `firmware::download` was made public to avoid duplicating
the curl/wget fallback logic.

## What was intentionally untouched

- `chord.rs`, `fwm.rs`, `gamepad.rs`, `panel.rs` — unrelated to the update path.
- The existing `restart()` (F4's mechanism) is reused as-is for the post-update
  exec; no new restart code.
- Headless mode never auto-updates: CI/e2e runs must not trigger a binary swap.

## Remaining risks / open items

1. **First real update untested** — the check runs against the current release
   (v0.7.0) and correctly reports "up to date". The download+swap path has not
   been exercised against a real newer release; a v0.7.1 release would be the
   first test. Until then the rollback is the `.prev` backup.
2. **Read-only install locations** — if the exe path is not user-writable
   (e.g. a read-only Flatpak mount), `apply` fails and the run continues with
   a visible note. The Deck's `~/bin/fm1-live` is user-writable (verified).
3. **GitHub layout assumption** — the redirect trick and asset naming are a
   contract of our release process; a broken layout means "update check failed"
   (graceful), not a bad install.
