//! Hermetic self-update test: a local HTTP server stands in for GitHub, so the
//! redirect trick, asset download, ELF check, atomic swap and `.prev` backup are
//! all exercised without touching the network or the running binary.

#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::thread;

fn tiny_elf() -> Vec<u8> {
    let mut v = vec![0x42u8; 2048];
    v[..4].copy_from_slice(b"\x7fELF");
    v
}

/// Serves `/releases/latest` → 302 → `/releases/tag/<tag>`, and the arch-matched
/// asset as `payload`. Each request is one connection; curl closes after it.
fn serve(tag: &'static str, payload: Vec<u8>) -> (String, thread::JoinHandle<()>) {
    let ln = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", ln.local_addr().unwrap());
    let h = thread::spawn(move || {
        for stream in ln.incoming() {
            let Ok(mut s) = stream else { break };
            let mut req = [0u8; 4096];
            let n = s.read(&mut req).unwrap_or(0);
            let line = String::from_utf8_lossy(&req[..n]);
            let path = line
                .lines()
                .next()
                .unwrap_or("")
                .split_whitespace()
                .nth(1)
                .unwrap_or("");
            if path == "/releases/latest" {
                let resp = format!(
                    "HTTP/1.1 302 Found\r\nLocation: /releases/tag/{tag}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = s.write_all(resp.as_bytes());
            } else if path.starts_with("/releases/tag/") {
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            } else if path.ends_with(&format!("/fm1-live-{}", std::env::consts::ARCH)) {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.write_all(&payload);
            } else {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        }
    });
    (base, h)
}

fn run(bin: &std::path::Path, base: &str, target: &std::path::Path, arg: &str) -> (i32, String) {
    let out = Command::new(bin)
        .arg(arg)
        .env("FM1_UPDATE_BASE", base)
        .env("FM1_UPDATE_TARGET", target)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn check_and_update_now_swap_the_binary_and_keep_a_backup() {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_fm1-live"));
    let dir = std::env::temp_dir().join(format!("fm1-update-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("fm1-live");
    let original = std::fs::read(exe).unwrap();
    std::fs::write(&target, &original).unwrap();

    let payload = tiny_elf();
    let (base, server) = serve("v9.9.9", payload.clone());

    // --check-update reports the newer tag without installing.
    let (code, out) = run(exe, &base, &target, "--check-update");
    assert_eq!(code, 2, "newer tag => exit 2; got {out}");
    assert!(out.contains("update available: v9.9.9"), "{out}");
    assert_eq!(std::fs::read(&target).unwrap(), original);

    // --update-now downloads, verifies ELF, backs up and swaps.
    let (code, out) = run(exe, &base, &target, "--update-now");
    assert_eq!(code, 0, "forced install => exit 0; got {out}");
    assert!(out.contains("updated to v9.9.9"), "{out}");
    assert_eq!(std::fs::read(&target).unwrap(), payload);
    assert_eq!(
        std::fs::read(target.with_extension("prev")).unwrap(),
        original,
        ".prev must hold the previous binary"
    );

    // No restart loop: --update-now exits rather than re-executing itself.
    let (code, out) = run(exe, &base, &target, "--check-update");
    assert_eq!(code, 2, "{out}");

    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn update_now_forces_a_repull_even_below_the_running_version() {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_fm1-live"));
    let dir = std::env::temp_dir().join(format!("fm1-update-force-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("fm1-live");
    let original = std::fs::read(exe).unwrap();
    std::fs::write(&target, &original).unwrap();

    let payload = tiny_elf();
    let (base, server) = serve("v0.0.1", payload.clone());
    let (code, out) = run(exe, &base, &target, "--update-now");
    assert_eq!(code, 0, "forced re-pull => exit 0; got {out}");
    assert_eq!(std::fs::read(&target).unwrap(), payload);

    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}
