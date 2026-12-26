//! Firmware catalog + package management for Deck-friendly use.
//!
//! Looks for `web/firmwares.json` in the current dir (repo checkout), then in the
//! user data dir. Downloads missing packages via `curl`/`wget` (no extra Rust HTTP dep).
//! Catalog can be refreshed from the upstream fm1-emu repo.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const CATALOG_URL: &str =
    "https://raw.githubusercontent.com/joakimeriksson/fm1-emu/master/web/firmwares.json";
const HUB_CATALOG_URL: &str = "https://thefirmwarehub.com/catalog.json";
const HUB_BASE: &str = "https://thefirmwarehub.com/";
const CATALOG_MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);

pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("FM1_DATA_DIR") {
        return PathBuf::from(d);
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("fm1-emu");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/fm1-emu");
    }
    PathBuf::from("reference")
}

pub fn catalog_path() -> PathBuf {
    let local = PathBuf::from("web/firmwares.json");
    if local.exists() {
        return local;
    }
    data_dir().join("web/firmwares.json")
}

pub fn firmware_dir() -> PathBuf {
    let local = PathBuf::from("reference/firmwares");
    if local.exists() {
        return local;
    }
    data_dir().join("firmwares")
}

pub fn read_catalog_text() -> Option<String> {
    fs::read_to_string(catalog_path()).ok()
}

fn age(path: &Path) -> Option<Duration> {
    fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()
}

pub fn download(url: &str, dest: &Path) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("part");
    let status = Command::new("curl")
        .args(["-fL", "--connect-timeout", "10", "--max-time", "300", "-o"])
        .arg(&tmp)
        .arg(url)
        .status()
        .or_else(|_| {
            Command::new("wget")
                .args(["-O"])
                .arg(&tmp)
                .arg(url)
                .status()
        })?;
    if !status.success() {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::other(format!(
            "download failed ({status}): {url}"
        )));
    }
    // basic sanity: non-empty
    let meta = fs::metadata(&tmp)?;
    if meta.len() < 16 {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::other(format!(
            "downloaded file too small: {url}"
        )));
    }
    fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn refresh_catalog(force: bool) -> io::Result<PathBuf> {
    let path = catalog_path();
    if !force {
        if let Some(a) = age(&path) {
            if a < CATALOG_MAX_AGE {
                return Ok(path);
            }
        }
    }
    eprintln!("firmware catalog: updating from {CATALOG_URL}");
    download(CATALOG_URL, &path)?;
    Ok(path)
}

pub fn refresh_catalog_background() {
    std::thread::spawn(|| {
        if let Err(e) = refresh_catalog(false) {
            eprintln!("firmware catalog update skipped: {e}");
        }
        if let Err(e) = hub_refresh(false) {
            eprintln!("firmware hub catalog update skipped: {e}");
        }
    });
}

fn hub_catalog_path() -> PathBuf {
    data_dir().join("web/hub-catalog.json")
}

/// Refresh the Firmware Hub catalogue (contains every downloadable `.fwsc`,
/// including hub-only firmwares such as `infekt` that are not in upstream's
/// `web/firmwares.json`).
pub fn hub_refresh(force: bool) -> io::Result<PathBuf> {
    let path = hub_catalog_path();
    if !force {
        if let Some(a) = age(&path) {
            if a < CATALOG_MAX_AGE {
                return Ok(path);
            }
        }
    }
    eprintln!("firmware catalog: updating from {HUB_CATALOG_URL}");
    download(HUB_CATALOG_URL, &path)?;
    Ok(path)
}

/// Parse the `"firmwares": [ {...}, ... ]` array of the hub catalogue into
/// (id, name, version, local_path, package_url). Brace-depth scanning keeps
/// nested objects (e.g. `fmhub.data`) from being mistaken for firmware entries.
pub fn parse_hub_catalog(text: &str) -> Vec<(String, String, String, String, String)> {
    let Some(start) = text.find("\"firmwares\"") else {
        return Vec::new();
    };
    let Some(bracket) = text[start..].find('[') else {
        return Vec::new();
    };
    let bytes = text[start + bracket..].as_bytes();
    let dir = firmware_dir();
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut obj_start = None;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        if let Some(s) = obj_start.take() {
                            let obj = std::str::from_utf8(&bytes[s..=i]).unwrap_or("");
                            let Some(id) = field_top(obj, "id") else {
                                continue;
                            };
                            let Some(pkg) = field_top(obj, "pkg") else {
                                continue;
                            };
                            let name = field_top(obj, "name").unwrap_or_else(|| id.clone());
                            let ver = field_top(obj, "version").unwrap_or_default();
                            let url = format!("{HUB_BASE}{}", pkg.trim_start_matches('/'));
                            let path = dir.join(format!("{id}.fwsc"));
                            out.push((
                                id,
                                name,
                                ver,
                                path.to_string_lossy().into_owned(),
                                url,
                            ));
                        }
                    }
                }
                b']' if depth == 0 => break,
                _ => {}
            }
        }
        i += 1;
    }
    out
}

/// The cached hub catalogue (empty if it has not been downloaded yet).
pub fn hub_entries() -> Vec<(String, String, String, String, String)> {
    let Ok(text) = fs::read_to_string(hub_catalog_path()) else {
        return Vec::new();
    };
    parse_hub_catalog(&text)
}

/// Upstream catalogue first; hub-only entries appended (ids already present
/// keep their upstream package). This is what the on-screen firmware menu shows.
pub fn all_catalog_entries() -> Vec<(String, String, String, String, String)> {
    let mut all = catalog_entries();
    let mut seen: std::collections::HashSet<String> =
        all.iter().map(|e| e.0.clone()).collect();
    for entry in hub_entries() {
        if seen.insert(entry.0.clone()) {
            all.push(entry);
        }
    }
    all
}

fn field(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let at = obj.find(&needle)? + needle.len();
    Some(obj[at..at + obj[at..].find('"')?].to_string())
}

/// Read a string field from the top level of one JSON object (nested objects
/// with the same key are ignored).
fn field_top(obj: &str, key: &str) -> Option<String> {
    let prefix = format!("\"{key}\":");
    let bytes = obj.as_bytes();
    let pb = prefix.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            if depth == 1 && bytes[i..].starts_with(pb) {
                let mut j = i + pb.len();
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\n' | b'\r') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    j += 1;
                    let mut val = Vec::new();
                    while j < bytes.len() {
                        if bytes[j] == b'\\' && j + 1 < bytes.len() {
                            val.push(bytes[j + 1]);
                            j += 2;
                            continue;
                        }
                        if bytes[j] == b'"' {
                            return String::from_utf8(val).ok();
                        }
                        val.push(bytes[j]);
                        j += 1;
                    }
                }
            }
            in_str = true;
            i += 1;
            continue;
        }
        match c {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    None
}

pub fn catalog_entries() -> Vec<(String, String, String, String, String)> {
    // (id, name, version, local_path, package_url)
    let Some(text) = read_catalog_text() else {
        return Vec::new();
    };
    let dir = firmware_dir();
    text.split("{ \"id\"")
        .skip(1)
        .filter_map(|chunk| {
            let obj = format!("{{ \"id\"{chunk}");
            if obj.contains("\"byo\": true") {
                return None;
            }
            let id = field(&obj, "id")?;
            let name = field(&obj, "name").unwrap_or_else(|| id.clone());
            let ver = field(&obj, "version").unwrap_or_default();
            let url = field(&obj, "package").unwrap_or_default();
            let path = dir
                .join(format!("{id}.fwsc"))
                .to_string_lossy()
                .into_owned();
            Some((id, name, ver, path, url))
        })
        .collect()
}

pub fn ensure_firmware(id: &str) -> Result<(String, String), String> {
    let mut cat = catalog_entries();
    if cat.is_empty() {
        // try a forced refresh once
        let _ = refresh_catalog(true);
        cat = catalog_entries();
    }
    let found = cat.into_iter().find(|f| f.0 == id).or_else(|| {
        // hub-only firmware (e.g. infekt): fetch/refresh the hub catalogue once
        let mut hub = hub_entries();
        if hub.is_empty() {
            let _ = hub_refresh(true);
            hub = hub_entries();
        }
        hub.into_iter().find(|f| f.0 == id)
    });
    let (id, name, ver, path, url) = found.ok_or_else(|| {
        format!(
            "no firmware {id:?} in catalog ({}) or hub ({})",
            catalog_path().display(),
            hub_catalog_path().display()
        )
    })?;
    let p = PathBuf::from(&path);
    let sidecar = p.with_extension("ver");
    let update = needs_firmware_update(&p, &ver, &sidecar);
    if !p.exists() || update {
        if url.is_empty() {
            if p.exists() {
                return Ok((format!("{name} {ver}").trim().to_string(), path));
            }
            return Err(format!("firmware {id} has no package URL"));
        }
        eprintln!(
            "firmware {id}: {} {url}",
            if update { "updating to" } else { "downloading" }
        );
        match download(&url, &p) {
            Ok(()) => {
                if !ver.is_empty() {
                    let _ = fs::write(&sidecar, &ver);
                }
                eprintln!("firmware {id}: saved to {}", p.display());
            }
            Err(e) if p.exists() => {
                eprintln!("firmware {id}: update failed ({e}); keeping installed package");
            }
            Err(e) => return Err(format!("firmware {id}: {e}")),
        }
    } else if !ver.is_empty() && !sidecar.exists() {
        // One-time migration: record the version of an already-cached package.
        let _ = fs::write(&sidecar, &ver);
    }
    Ok((format!("{name} {ver}").trim().to_string(), path))
}

/// Whether an installed package must be re-downloaded because the catalogue/hub
/// advertises a newer version. `<id>.ver` records the version we last installed;
/// a cached package without that sidecar is left alone so an upgrade never
/// re-downloads every firmware at once.
fn needs_firmware_update(path: &Path, ver: &str, sidecar: &Path) -> bool {
    if ver.is_empty() || !path.exists() {
        return false;
    }
    fs::read_to_string(sidecar)
        .map(|old| old.trim() != ver)
        .unwrap_or(false)
}

pub fn sync(ids: &[String]) -> Result<(), String> {
    refresh_catalog(true).map_err(|e| e.to_string())?;
    let cat = catalog_entries();
    let want: Vec<_> = if ids.is_empty() {
        cat
    } else {
        ids.iter()
            .filter_map(|want| cat.iter().find(|f| &f.0 == want).cloned())
            .collect()
    };
    for (id, _name, _ver, path, url) in want {
        if url.is_empty() {
            continue;
        }
        let p = PathBuf::from(&path);
        eprintln!("firmware {id}: downloading {}", url);
        download(&url, &p).map_err(|e| format!("{id}: {e}"))?;
    }
    eprintln!(
        "firmware sync: done ({} files in {})",
        fs::read_dir(firmware_dir()).map(|d| d.count()).unwrap_or(0),
        firmware_dir().display()
    );
    Ok(())
}

fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

#[derive(Debug, Clone, Default)]
pub struct LastFirmware {
    pub id: Option<String>,
    pub path: Option<String>,
}

pub fn load_last_firmware() -> LastFirmware {
    let path = state_path();
    let Ok(text) = fs::read_to_string(path) else {
        return LastFirmware::default();
    };
    // tiny JSON-ish parse: {"id":"...","path":"..."}
    let get = |k: &str| -> Option<String> {
        let needle = format!("\"{}\":\"", k);
        let at = text.find(&needle)? + needle.len();
        let rest = &text[at..];
        let end = rest.find('"')?;
        let v = rest[..end].to_string();
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    };
    LastFirmware {
        id: get("id"),
        path: get("path"),
    }
}

pub fn save_last_firmware(id: Option<&str>, path: Option<&str>) {
    let p = state_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let idv = id.map(esc).unwrap_or_default();
    let pv = path.map(esc).unwrap_or_default();
    let text = format!("{{\"id\":\"{}\",\"path\":\"{}\"}}\n", idv, pv);
    if let Err(e) = fs::write(&p, text) {
        eprintln!("firmware state: could not save {}: {e}", p.display());
    }
}

pub fn default_firmware_id() -> String {
    "felucca".to_string()
}

/// The ids whose package is on disk (a `.fwsc` in the firmware dir).
/// Delete a locally cached firmware package. Returns true if removed.
pub fn remove_firmware(id: &str) -> Result<bool, String> {
    let p = firmware_dir().join(format!("{id}.fwsc"));
    if !p.exists() {
        return Ok(false);
    }
    std::fs::remove_file(&p).map_err(|e| format!("remove {}: {e}", p.display()))?;
    let _ = std::fs::remove_file(p.with_extension("ver"));
    Ok(true)
}

pub fn local_firmwares() -> Vec<String> {
    let Ok(d) = fs::read_dir(firmware_dir()) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = d
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            e.file_name()
                .to_string_lossy()
                .into_owned()
                .strip_suffix(".fwsc")
                .map(str::to_string)
        })
        .collect();
    ids.sort();
    ids
}

fn favorites_path() -> PathBuf {
    data_dir().join("favorites.json")
}

/// The starred firmware ids, in the order to show them (as saved; unknown ids are
/// kept — the catalog may lag the stars).
pub fn load_favorites() -> Vec<String> {
    let Ok(text) = fs::read_to_string(favorites_path()) else {
        return Vec::new();
    };
    // the file is our own: ["id","id",…]. Split on '"' and take every other segment
    // (the ones between quotes). ["a","b"] -> ['[', 'a', ',', 'b', ']\n'] -> indices 1,3 are values.
    text.split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .filter_map(|(_, s)| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        })
        .collect()
}

pub fn save_favorites(favs: &[String]) {
    let p = favorites_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let inner: Vec<&str> = favs.iter().map(|f| f.as_str()).collect();
    let text = format!(
        "[{}]\n",
        inner
            .into_iter()
            .map(|f| format!("\"{}\"", f.replace('"', "\\\"")))
            .collect::<Vec<_>>()
            .join(",")
    );
    if let Err(e) = fs::write(&p, text) {
        eprintln!("firmware favorites: could not save {}: {e}", p.display());
    }
}

/// Install a firmware listed in the Firmware Hub catalogue by id (e.g. `infekt`).
/// Also accepts the common alias `infekted` and case-insensitive matches.
/// Returns (display name, local path).
pub fn install_external(id: &str) -> Result<(String, String), String> {
    let mut hub = hub_entries();
    if hub.is_empty() {
        let _ = hub_refresh(true);
        hub = hub_entries();
    }
    let want = if id.eq_ignore_ascii_case("infekted") {
        "infekt"
    } else {
        id
    };
    let (hid, name, ver, path, url) = hub
        .into_iter()
        .find(|(hid, _, _, _, _)| hid.eq_ignore_ascii_case(want))
        .ok_or_else(|| format!("no firmware {id:?} in hub catalogue ({})", hub_catalog_path().display()))?;
    let p = PathBuf::from(&path);
    let sidecar = p.with_extension("ver");
    let label = format!("{name} {ver}").trim().to_string();
    if p.exists() && !needs_firmware_update(&p, &ver, &sidecar) {
        return Ok((label, path));
    }
    eprintln!("firmware {hid}: downloading from {url}");
    download(&url, &p).map_err(|e| format!("{hid}: {e}"))?;
    if !ver.is_empty() {
        let _ = fs::write(&sidecar, &ver);
    }
    eprintln!("firmware {hid}: saved to {}", p.display());
    Ok((label, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_round_trip_through_the_file() {
        let d = std::env::temp_dir().join(format!("fm1-fav-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&d);
        std::env::set_var("FM1_DATA_DIR", &d);
        save_favorites(&["a".into(), "b".into()]);
        assert_eq!(load_favorites(), vec!["a".to_string(), "b".to_string()]);
        save_favorites(&[]);
        assert!(load_favorites().is_empty());
        std::env::remove_var("FM1_DATA_DIR");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn hub_catalog_parser_reads_packages_and_ignores_nested_objects() {
        let json = r#"{
 "license": {"license": "CC-BY-4.0"},
 "firmwares": [
  {
   "id": "infekt",
   "name": "InfeKt-FM1",
   "version": "1.32.2",
   "fmhub": {"data": {"name": "not this one", "pkg": "nope.fwsc"}},
   "pkg": "fw/infekt-1.32.2.fwsc"
  },
  {
   "id": "zp12",
   "name": "zp12",
   "version": "3.0",
   "pkg": "fw/zp12-3.0.fwsc"
  }
 ],
 "creators": [{"id": "someone"}]
}"#;
        let entries = parse_hub_catalog(json);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "infekt");
        assert_eq!(entries[0].1, "InfeKt-FM1");
        assert_eq!(entries[0].2, "1.32.2");
        assert_eq!(entries[0].4, "https://thefirmwarehub.com/fw/infekt-1.32.2.fwsc");
        assert_eq!(entries[1].0, "zp12");
    }

    #[test]
    fn installed_firmware_updates_only_on_a_version_bump() {
        let d = std::env::temp_dir().join(format!("fm1-fwver-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&d);
        let pkg = d.join("demo.fwsc");
        let ver = d.join("demo.ver");
        fs::write(&pkg, b"not a real package").unwrap();

        // No sidecar: one-time migration, never force a re-download of cached packages.
        assert!(!needs_firmware_update(&pkg, "1.0", &ver));
        fs::write(&ver, "1.0").unwrap();
        assert!(!needs_firmware_update(&pkg, "1.0", &ver));
        assert!(needs_firmware_update(&pkg, "1.1", &ver));
        assert!(!needs_firmware_update(&pkg, "", &ver));

        let _ = fs::remove_dir_all(&d);
    }
}
