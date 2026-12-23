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

fn download(url: &str, dest: &Path) -> io::Result<()> {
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
    });
}

fn field(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let at = obj.find(&needle)? + needle.len();
    Some(obj[at..at + obj[at..].find('"')?].to_string())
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
    let (id, name, ver, path, url) = cat.into_iter().find(|f| f.0 == id).ok_or_else(|| {
        format!(
            "no firmware {id:?} in catalog ({})",
            catalog_path().display()
        )
    })?;
    let p = PathBuf::from(&path);
    if !p.exists() {
        if url.is_empty() {
            return Err(format!("firmware {id} has no package URL"));
        }
        eprintln!("firmware {id}: downloading {url}");
        download(&url, &p).map_err(|e| format!("firmware {id}: {e}"))?;
        eprintln!("firmware {id}: saved to {}", p.display());
    }
    Ok((format!("{name} {ver}").trim().to_string(), path))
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

/// Add an external firmware from thehub.com by id (e.g., "infekted").
/// Returns the path where it was saved.
pub fn install_external(id: &str) -> Result<(String, String), String> {
    let name = id.to_string(); // external firmwares get name = id
    let ver = "external".to_string();
    let url = format!("https://thefirmwarehub.com/fw/{id}/{id}.fwsc");
    let path = firmware_dir().join(format!("{id}.fwsc"));
    if path.exists() {
        return Ok((id.to_string(), path.display().to_string()));
    }
    eprintln!("firmware {id}: downloading from {url}");
    download(&url, &path).map_err(|e| format!("{id}: {e}"))?;
    eprintln!("firmware {id}: saved to {}", path.display());
    let label = format!("{name} {ver}");
    Ok((id.to_string(), path.display().to_string()))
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
}
