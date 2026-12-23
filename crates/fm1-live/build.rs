//! Build-time: convert share/fm1-icon.png into an ARGB u64 array for X11's icon.
//! minifb on Linux expects `Icon::try_from(&[u64])` where each u64 is A,R,G,B in
//! little-endian bytes. The array is written to `$OUT_DIR/icon_data.rs` and included
//! at compile time via `include!(concat!(env!("OUT_DIR"), "/icon_data.rs"))`.

use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let icon_path = Path::new(&manifest).join("../../share/fm1-icon.png");
    if !icon_path.exists() {
        // no icon yet; the build continues without it
        println!("cargo:warning=share/fm1-icon.png not found; building without an embedded icon");
        // Write a dummy empty icon so include! doesn't fail
        let out_dir = env::var("OUT_DIR").unwrap();
        fs::write(
            Path::new(&out_dir).join("icon_data.rs"),
            "&[]",
        )
        .ok();
        return;
    }
    let out_dir = env::var("OUT_DIR").unwrap();
    let script = Path::new(&manifest).join("../../scripts/png2argb.py");
    let dest = Path::new(&out_dir).join("icon_data.rs");
    let status = std::process::Command::new("python3")
        .arg(&script)
        .arg(&icon_path)
        .arg(&dest)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rerun-if-changed=../../share/fm1-icon.png");
            println!("cargo:rerun-if-changed=../../scripts/png2argb.py");
        }
        Ok(s) => {
            println!(
                "cargo:warning=png2argb.py exited {}: trying to continue without an icon",
                s
            );
            fs::write(&dest, "&[]").ok();
        }
        Err(e) => {
            println!("cargo:warning=png2argb.py failed: {e}; continuing without an icon");
            fs::write(&dest, "&[]").ok();
        }
    }
}
