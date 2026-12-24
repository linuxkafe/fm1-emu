# T010 plan — Automatic app self-update

## Phase 1 — Hostile Analysis

### Assumptions

- [KNOWN] The release process (manual + CI) publishes `fm1-live-<arch>` assets
  at `<repo>/releases/download/<tag>/fm1-live-<arch>` — verified on the v0.7.0
  release (six assets incl. `fm1-live-x86_64`/`fm1-live-aarch64`).
- [KNOWN] `<repo>/releases/latest` HTTP-redirects to
  `<repo>/releases/tag/vX.Y.Z` (GitHub behavior) — so `curl -w '%{url_effective}'`
  yields the tag with no JSON parsing, no API rate limit, no token.
- [KNOWN] On Linux the running process keeps its binary's inode open, so
  `rename(2)` over the exe path replaces the file for the *next* launch and
  `execve` of that path immediately after loads the new code — no "text busy".
- [ASSUMED] The installed location of `fm1-live` is user-writable
  (`~/bin/fm1-live` on the Deck, `deck-install.sh` layout). If false, the
  swap fails and the app must degrade to a visible notify and keep running.
- [INFERRED] GitHub releases of the fork stay the update source — the fork is
  where every v0.7.0+ release asset currently lives (`linuxkafe/fm1-emu`).
- [UNKNOWN] Whether the `FM1_UPDATE_BASE` override will be abused to point at
  untrusted mirrors — mitigated by TLS + operator's explicit choice of env.

### What wasn't specified

- Restart policy: chosen = seamless `exec` restart with the same args
  (F4's existing `restart()` path), not "exit and let the user relaunch".
- Update cadence: one check per launch (not a timer in the app) — simplest,
  and the app is normally launched fresh each gaming session.
- Signature verification: not required (same trust level as the firmware
  downloads, which also come from HTTPS); an ELF-magic + size sanity check
  guards against 404 HTML pages being installed.

### Alternatives I didn't choose

- **GitHub API `releases/latest` JSON** — rejected: JSON parsing of an
  untrusted-ish payload for a two-field job; redirect trick is one curl call.
- **Auto-update at runtime without restart** — impossible for the running
  executable's code on Linux without a second binary; the exec-restart is the
  standard pattern.
- **Updater as a separate installed helper (`fm1-updater`)** — rejected: a
  second binary doubles the release/deploy surface for zero benefit; the app
  already downloads firmware with curl.
- **Flatpak/Steam-managed updates only** — rejected: the user explicitly wants
  the app itself to update (the Steam shortcut points at `start.sh`).

### Invited contradiction

Weakest link: **`/proc/self/exe` may not be the right swap target when the
app is started through `start.sh`** — it resolves to `~/bin/fm1-live` (correct)
or, under Steam/Flatpak sandboxing, to a read-only mount (swap fails → we
notify and keep running; acceptable). Second: the redirect trick assumes GitHub
keeps the layout; a broken layout means "update check failed", not a bad
update. Disproving test: run `--check-update` on the Deck.

### Cost of being wrong

**Medium.** A bad swap corrupts the install — mitigated: one-level rollback
kept at `<exe>.prev`, atomic `rename`, size+ELF checks, and the launcher still
works if the user re-runs `deck-install.sh`.

## Phase 2 — Solution

### New: `crates/fm1-live/src/updater.rs`

- `base()` — `FM1_UPDATE_BASE` env or `https://github.com/linuxkafe/fm1-emu`.
- `latest_tag() -> Option<String>` — `curl -fsL --max-time 8 -o /dev/null
  -w '%{url_effective}' {base}/releases/latest`, parse the final `/tag/…`
  path segment.
- `is_newer(tag, current)` — numeric semver triple compare; `v0.7.0` vs
  `0.7.0` → false (never re-download the same version; dev builds with the
  same CARGO version are never downgraded).
- `asset_url(tag)` — `{base}/releases/download/{tag}/fm1-live-<arch>` with
  arch = `std::env::consts::ARCH` (`x86_64` / `aarch64`; anything else →
  Err("unsupported arch")).
- `apply(url, target: &Path) -> Result<()>` — download via the curl/wget
  helper (reused from `firmware.rs` by making `download` `pub`), require
  size ≥ 1024 and the `\x7fELF` magic on Unix, copy current target to
  `<target>.prev`, `rename` the new file over `<target>`.
- `target()` — `FM1_UPDATE_TARGET` env (test override) or `/proc/self/exe`
  (readlink).
- Unit tests: `is_newer` table (v0.8.0>0.7.0, v0.7.0 !> 0.7.0,
  v10.0.0>0.9.99, v0.10.0>0.9.9 numeric not lexicographic), `latest_tag`
  parsing from a canned URL string (pure fn), `asset_url` arch mapping.

### `main.rs` wiring

- `--check-update`: synchronous, prints `update: vX.Y.Z available` (exit 2) /
  `update: up to date (vX)` (exit 0) / `update: check failed: …` (exit 1).
- `--update-now`: forces `apply(latest asset, target)` regardless of
  "newer", then exits 0 with `updated: → <target>` (used to test the real
  path headlessly and for manual re-pulls).
- `--no-auto-update` / `FM1_AUTO_UPDATE=0`: disables the auto path.
- Auto path (non-headless only, desktop loop): a spawned thread runs
  `latest_tag` → if `is_newer` → `apply` on the real target; results come
  over an `mpsc` channel polled each frame:
  - success: `notify "update: v<new> installed, restarting…"` then
    `next = Some(std::env::args().skip(1).collect())` → existing
    `restart(&args)` execs the swapped binary (same firmware, same flags).
  - failure: `notify "update failed: <e> (retry on next launch)"`; run
    continues normally.
- Headless mode never auto-updates (protects CI/e2e from network side
  effects); `--check-update`/`--update-now` work in any mode.

### Docs

- `README-DECK.md`: auto-update section (what happens, how to disable,
  rollback via `.prev`, `FM1_UPDATE_*` env vars).
- Usage banner: one line about the new flags.

### Verification

- New unit tests green; hermetic e2e: local `std::net` HTTP server serving
  `releases/latest` (302 → `/releases/tag/v9.9.9`) and a fake
  `fm1-live-x86_64` payload; run the built binary with
  `FM1_UPDATE_BASE=http://127.0.0.1:<port>` + `FM1_UPDATE_TARGET=<fake exe>`
  + `--update-now` → the fake exe's bytes are replaced and exit 0.
- On the Deck: `--check-update` says `up to date (v0.7.0)` (release tag =
  current version) — proving the check runs and no false update triggers.

### NOT changed

- `chord.rs`, `fwm.rs`, `gamepad.rs`, `firmware.rs` parsing (only `download`
  gains `pub`), Flatpak manifest, release workflow.
