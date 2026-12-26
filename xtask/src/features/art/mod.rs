//! `cargo xtask art`: build the gallery's images from pinned public domain and CC0 sources
//!
//! `build` downloads every `source` in `xtask/art.lock` into `target/art-src`, checks its
//! sha256, runs `xtask/art/build.py` with the pinned Pillow through `uv` to crop and encode the
//! WebP files in `crates/gallery/assets/art`, writes `CREDITS.md` from the `credit` lines, and
//! records the outputs' hashes back into the lock.
//! `check` verifies the committed images against the lock without network or Python

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::shared::paths;
use crate::shared::pinned::{Lock, fetch};

fn lock() -> Result<Lock, String> {
    Lock::read(paths::root().join("xtask/art.lock"))
}

fn assets() -> PathBuf {
    paths::root().join("crates/gallery/assets/art")
}

/// `CREDITS.md` from the lock's `credit <name> <license> <page> <text>` lines
fn credits(lock: &Lock) -> Result<String, String> {
    let mut md = String::from(
        "# Gallery image credits\n\nBuilt by `cargo xtask art build` from the sources pinned in `xtask/art.lock`; every image is\nreleased under CC0 or is in the public domain, credited here as the sources ask\n\n| Image | Credit | License |\n| :--- | :--- | :--- |\n",
    );
    for line in &lock.header {
        let Some(rest) = line.strip_prefix("credit ") else { continue };
        let mut parts = rest.splitn(4, ' ');
        let (Some(name), Some(license), Some(page), Some(text)) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err(format!("malformed credit line: {line}"));
        };
        lock.source(name)?;
        md.push_str(&format!("| `{name}.webp` | [{}]({page}) | {license} |\n", text.replace('|', "\\|")));
    }
    Ok(md)
}

fn build() -> Result<(), String> {
    let lock = lock()?;
    let pillow = lock.pin("pillow")?;
    let cache = paths::root().join("target/art-src");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    for src in &lock.sources {
        fetch(src, &cache)?;
    }
    let out = assets();
    let status = Command::new("uv")
        .args(["run", "--no-project", "--with", &format!("pillow=={pillow}"), "python"])
        .arg(paths::root().join("xtask/art/build.py"))
        .args([&cache, &out])
        .args(lock.sources.iter().map(|s| &s.name))
        .status()
        .map_err(|e| format!("uv (https://docs.astral.sh/uv/) is needed to run Pillow: {e}"))?;
    if !status.success() {
        return Err(format!("build.py failed: {status}"));
    }
    fs::write(out.join("CREDITS.md"), credits(&lock)?).map_err(|e| e.to_string())?;
    let n = lock.write_outputs(&out, &[".webp", ".md"])?;
    println!("built {n} files into {}", out.display());
    Ok(())
}

fn check() -> Result<(), String> {
    let n = lock()?.check_outputs(&assets(), "cargo xtask art build")?;
    println!("{n} gallery art files match art.lock");
    Ok(())
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["build"] => build(),
        ["check"] => check(),
        _ => Err("usage: cargo xtask art build|check".into()),
    }
}
