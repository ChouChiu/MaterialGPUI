//! `cargo xtask fonts`: build the embedded static fonts from pinned variable sources
//!
//! `build` downloads every `source` in `xtask/fonts.lock` into `target/fonts-src`, checks its
//! sha256, runs `xtask/fonts/build.py` with the pinned fonttools through `uv`, copies the
//! licenses, and records the outputs' hashes back into the lock.
//! `check` verifies the committed outputs against the lock without network or Python

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::shared::paths;
use crate::shared::pinned::{Lock, fetch};

fn lock() -> Result<Lock, String> {
    Lock::read(paths::root().join("xtask/fonts.lock"))
}

fn assets() -> PathBuf {
    paths::root().join("crates/material-gpui/assets/fonts")
}

fn build() -> Result<(), String> {
    let lock = lock()?;
    let fonttools = lock.pin("fonttools")?;
    let cache = paths::root().join("target/fonts-src");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let get = |name: &str| fetch(lock.source(name)?, &cache);
    let (symbols, flex) = (get("symbols")?, get("roboto-flex")?);
    let out = assets();
    let status = Command::new("uv")
        .args(["run", "--no-project", "--with", &format!("fonttools=={fonttools}"), "python"])
        .arg(paths::root().join("xtask/fonts/build.py"))
        .args([&symbols, &flex, &out])
        .status()
        .map_err(|e| format!("uv (https://docs.astral.sh/uv/) is needed to run fonttools: {e}"))?;
    if !status.success() {
        return Err(format!("build.py failed: {status}"));
    }
    for (name, file) in [("symbols-license", "MaterialSymbols-LICENSE.txt"), ("roboto-flex-license", "RobotoFlex-OFL.txt")] {
        fs::copy(get(name)?, out.join(file)).map_err(|e| e.to_string())?;
    }
    let n = lock.write_outputs(&out, &[".ttf"])?;
    println!("built {n} fonts into {}", out.display());
    Ok(())
}

fn check() -> Result<(), String> {
    let n = lock()?.check_outputs(&assets(), "cargo xtask fonts build")?;
    println!("{n} embedded fonts match fonts.lock");
    Ok(())
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["build"] => build(),
        ["check"] => check(),
        _ => Err("usage: cargo xtask fonts build|check".into()),
    }
}
