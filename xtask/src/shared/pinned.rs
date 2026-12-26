//! Pinned downloads and built outputs recorded in a lock file (`fonts.lock`, `art.lock`)
//!
//! A lock lists `source <name> <sha256> <url>` lines, downloaded into a cache under `target/`
//! and verified, and `output <file> <sha256>` lines for the committed files built from them,
//! which `check` verifies offline. Every other line is kept verbatim when outputs are rewritten

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::net::curl;

pub struct Source {
    pub name: String,
    pub sha256: String,
    pub url: String,
}

pub struct Lock {
    pub path: PathBuf,
    pub sources: Vec<Source>,
    pub outputs: Vec<(String, String)>,
    /// Lines other than outputs, including sources and comments, in their original order
    pub header: Vec<String>,
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Lock {
    pub fn read(path: PathBuf) -> Result<Self, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = fs::read_to_string(&path).map_err(|e| format!("{name}: {e}"))?;
        let mut lock = Lock { path, sources: Vec::new(), outputs: Vec::new(), header: Vec::new() };
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["source", name, sha, url] => {
                    lock.sources.push(Source { name: name.to_string(), sha256: sha.to_string(), url: url.to_string() })
                }
                ["output", file, sha] => {
                    lock.outputs.push((file.to_string(), sha.to_string()));
                    continue;
                }
                _ => {}
            }
            lock.header.push(line.to_string());
        }
        Ok(lock)
    }

    /// The value of a `<key> <value>` line, such as a tool version pin
    pub fn pin(&self, key: &str) -> Result<String, String> {
        self.header
            .iter()
            .find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix(' ')).map(|v| v.trim().to_string()))
            .ok_or_else(|| format!("{} is missing the `{key}` pin", self.path.display()))
    }

    pub fn source(&self, name: &str) -> Result<&Source, String> {
        self.sources.iter().find(|s| s.name == name).ok_or_else(|| format!("{} has no source `{name}`", self.path.display()))
    }

    /// Record the hashes of the files in `dir` whose names end with one of `extensions` as the outputs
    pub fn write_outputs(&self, dir: &Path, extensions: &[&str]) -> Result<usize, String> {
        let mut files: Vec<String> = fs::read_dir(dir)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| extensions.iter().any(|x| n.ends_with(x)))
            .collect();
        files.sort();
        let mut text = self.header.join("\n");
        for f in &files {
            let bytes = fs::read(dir.join(f)).map_err(|e| e.to_string())?;
            text.push_str(&format!("\noutput {f} {}", sha256(&bytes)));
        }
        text.push('\n');
        fs::write(&self.path, text).map_err(|e| e.to_string())?;
        Ok(files.len())
    }

    /// Verify every recorded output in `dir` without network access
    pub fn check_outputs(&self, dir: &Path, rebuild: &str) -> Result<usize, String> {
        let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if self.outputs.is_empty() {
            return Err(format!("{name} records no outputs, run `{rebuild}`"));
        }
        for (file, want) in &self.outputs {
            let bytes = fs::read(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
            if sha256(&bytes) != *want {
                return Err(format!("{file} differs from {name}, rebuild with `{rebuild}`"));
            }
        }
        Ok(self.outputs.len())
    }
}

/// Path of a verified source in the download cache, fetching it if missing or stale
pub fn fetch(src: &Source, cache: &Path) -> Result<PathBuf, String> {
    let path = cache.join(&src.name);
    if fs::read(&path).is_ok_and(|b| sha256(&b) == src.sha256) {
        return Ok(path);
    }
    let body = curl(&src.url)?;
    let got = sha256(&body);
    if got != src.sha256 {
        return Err(format!("{}: sha256 {got} does not match the lock {}", src.name, src.sha256));
    }
    fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path)
}
