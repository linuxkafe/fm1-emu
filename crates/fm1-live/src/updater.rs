//! Automatic self-update: find the newest `fm1-emu` release and install its
//! `fm1-live` binary over the one that is running.
//!
//! No API token, no JSON: `<repo>/releases/latest` redirects to
//! `<repo>/releases/tag/vX.Y.Z`, so one `curl` gives the tag, and the asset
//! layout is fixed by our release process. The swap is a `rename` over the
//! running exe (Linux keeps the old inode open; the new file is what the next
//! `exec` loads), with a one-level backup at `<exe>.prev`.

use std::path::{Path, PathBuf};
use std::process::Command;

const DEFAULT_BASE: &str = "https://github.com/linuxkafe/fm1-emu";

/// Where the release page lives (env-overridable so the swap can be tested
/// against a local server without touching GitHub).
pub fn base() -> String {
    std::env::var("FM1_UPDATE_BASE").unwrap_or_else(|_| DEFAULT_BASE.to_string())
}

/// The newest release's tag (`vX.Y.Z`), or `None` when the page cannot be
/// reached. One follow-redirects curl; the tag is the last path segment of the
/// final URL.
pub fn latest_tag() -> Option<String> {
    let url = format!("{}/releases/latest", base());
    let out = Command::new("curl")
        .args([
            "-fsL",
            "--max-time",
            "8",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
            &url,
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    parse_tag(&String::from_utf8_lossy(&out.stdout)).map(String::from)
}

/// The last `/tag/<name>` path segment of a GitHub release URL. Pure, so it
/// can be tested without a network.
fn parse_tag(redirected_url: &str) -> Option<&str> {
    let segs: Vec<&str> = redirected_url.split('/').collect();
    let i = segs.iter().rposition(|s| *s == "tag")? + 1;
    segs.get(i).copied().filter(|s| !s.is_empty())
}

/// `v0.8.0` is newer than `0.7.0`; the same version is not. Numeric compare
/// per component (so `v0.10.0` beats `v0.9.9`).
pub fn is_newer(tag: &str, current: &str) -> bool {
    let mut t = tag.strip_prefix('v').unwrap_or(tag);
    // keep the `X.Y.Z` part only
    t = &t[..t.find('-').unwrap_or(t.len())];
    let c = &current[..current.find('-').unwrap_or(current.len())];
    let nums = |s: &str| {
        s.split('.')
            .map(|x| x.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let (a, b) = (nums(t), nums(c));
    let a: std::cmp::Ordering = a
        .iter()
        .zip(b.iter().chain(std::iter::repeat(&0)))
        .take(3)
        .fold(std::cmp::Ordering::Equal, |o, (x, y)| o.then(x.cmp(y)));
    a == std::cmp::Ordering::Greater
}

/// The release asset URL for this machine's architecture.
pub fn asset_url(tag: &str) -> Result<String, String> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        other => {
            return Err(format!(
                "self-update: no release asset for architecture `{other}`"
            ))
        }
    };
    Ok(format!(
        "{}/releases/download/{tag}/fm1-live-{arch}",
        base()
    ))
}

/// Where the running binary lives (or the test override).
pub fn target() -> PathBuf {
    if let Some(t) = std::env::var_os("FM1_UPDATE_TARGET") {
        return PathBuf::from(t);
    }
    std::fs::read_link("/proc/self/exe").unwrap_or_else(|_| PathBuf::from("fm1-live"))
}

/// Download `url` over `target`, keeping a `<target>.prev` backup of whatever
/// is there now. Refuses payloads that are not a plausible ELF executable.
pub fn apply(url: &str, target: &Path) -> Result<(), String> {
    let new = target.with_extension("new");
    crate::firmware::download(url, &new).map_err(|e| format!("download: {e}"))?;
    let bytes = std::fs::read(&new).map_err(|e| format!("read: {e}"))?;
    if bytes.len() < 1024 || !bytes.starts_with(b"\x7fELF") {
        let _ = std::fs::remove_file(&new);
        return Err(format!(
            "downloaded file is not an ELF executable ({} bytes) — not installing",
            bytes.len()
        ));
    }
    if target.exists() {
        let prev = target.with_extension("prev");
        std::fs::copy(target, &prev)
            .map_err(|e| format!("backup {prev:?}: {e}"))?;
    }
    std::fs::rename(&new, target).map_err(|e| format!("swap {target:?}: {e}"))?;
    Ok(())
}

/// The one check the app runs at startup: newest tag, or the current version
/// when nothing is newer / the check cannot run.
pub fn check() -> Result<Option<String>, String> {
    let current = env!("CARGO_PKG_VERSION");
    match latest_tag() {
        Some(tag) if is_newer(&tag, current) => Ok(Some(tag)),
        Some(_) => Ok(None),
        None => Err(format!(
            "could not reach {} (offline or no curl?)",
            base()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_is_the_last_path_segment_after_tag() {
        assert_eq!(
            parse_tag("https://github.com/linuxkafe/fm1-emu/releases/tag/v0.7.0"),
            Some("v0.7.0")
        );
        assert_eq!(
            parse_tag("https://github.com/linuxkafe/fm1-emu/releases/latest"),
            None,
            "no /tag/ segment: not a resolved URL"
        );
    }

    #[test]
    fn a_strictly_higher_semver_is_newer() {
        assert!(is_newer("v0.8.0", "0.7.0"));
        assert!(is_newer("v0.10.0", "0.9.9"), "numeric, not lexicographic");
        assert!(is_newer("v10.0.0", "9.99.99"));
        assert!(!is_newer("v0.7.0", "0.7.0"), "the same version is not newer");
        assert!(!is_newer("v0.6.0", "0.7.0"), "an older version is never newer");
    }

    #[test]
    fn the_asset_url_names_the_right_architecture() {
        let url = asset_url("v0.8.0").expect("this arch has an asset");
        assert!(url.contains("/releases/download/v0.8.0/fm1-live-"));
        assert!(
            url.ends_with("x86_64") || url.ends_with("aarch64"),
            "{url}"
        );
    }
}
