//! `cargo xtask spec-audit`: compare the component catalog with m3.material.io
//!
//! Reports component families Google has added, spec pages updated since they were last reviewed,
//! and catalog entries that no longer exist upstream. `--accept` records the current upstream
//! dates in `xtask/spec-audit.lock` after the changes have been reviewed

use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use crate::shared::paths;

const SITEMAP: &str = "https://m3.material.io/sitemap.xml";

/// Pages under `/components/` that index other components rather than describe one
const INDEX_PAGES: &[&str] = &["all-buttons"];

/// Component slug to the newest `lastmod` among its pages
fn upstream() -> Result<BTreeMap<String, String>, String> {
    let out = Command::new("curl").args(["-fsSL", "--retry", "3", "-m", "60", SITEMAP]).output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("curl {SITEMAP}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(parse_sitemap(&String::from_utf8_lossy(&out.stdout)))
}

fn parse_sitemap(xml: &str) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for url in xml.split("<url>").skip(1) {
        let Some(loc) = between(url, "<loc>", "</loc>") else { continue };
        let Some(path) = loc.strip_prefix("https://m3.material.io/components/") else { continue };
        let slug = path.split(['/', '?', '#']).next().unwrap_or("");
        if slug.is_empty() || slug.contains(':') || INDEX_PAGES.contains(&slug) {
            continue;
        }
        let date = between(url, "<lastmod>", "</lastmod>").unwrap_or("").to_string();
        let entry = map.entry(slug.to_string()).or_default();
        if date > *entry {
            *entry = date;
        }
    }
    map
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &s[s.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// Slugs declared in `features::CATALOG`, read from source so xtask does not build GPUI
fn catalog() -> Result<Vec<String>, String> {
    let src = fs::read_to_string(paths::root().join("crates/material-gpui/src/features/mod.rs")).map_err(|e| e.to_string())?;
    Ok(src.split("slug: \"").skip(1).filter_map(|s| s.split('"').next()).map(str::to_string).collect())
}

fn lock_path() -> std::path::PathBuf {
    paths::root().join("xtask/spec-audit.lock")
}

fn read_lock() -> BTreeMap<String, String> {
    fs::read_to_string(lock_path())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(' '))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn write_lock(map: &BTreeMap<String, String>) -> Result<(), String> {
    let mut out = String::from("# Component slug and the m3.material.io lastmod date it was last reviewed at\n");
    for (k, v) in map {
        out.push_str(&format!("{k} {v}\n"));
    }
    fs::write(lock_path(), out).map_err(|e| e.to_string())
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let accept = match args {
        [] => false,
        ["--accept"] => true,
        _ => return Err("usage: cargo xtask spec-audit [--accept]".into()),
    };
    let up = upstream()?;
    if up.is_empty() {
        return Err("sitemap listed no components".into());
    }
    let implemented = catalog()?;
    let reviewed = read_lock();
    audit(&up, &implemented, &reviewed, accept)?;
    if accept {
        write_lock(&up)?;
        println!("\nrecorded {} review dates in xtask/spec-audit.lock", up.len());
    }
    Ok(())
}

fn audit(up: &BTreeMap<String, String>, implemented: &[String], reviewed: &BTreeMap<String, String>, accept: bool) -> Result<(), String> {
    let mut new = Vec::new();
    let mut changed = Vec::new();
    for (slug, date) in up {
        match reviewed.get(slug) {
            None => new.push(format!("{slug} ({date})")),
            Some(seen) if date > seen => changed.push(format!("{slug} {seen} -> {date}")),
            _ => {}
        }
    }
    let gone: Vec<&String> = implemented.iter().filter(|s| !up.contains_key(*s)).collect();
    let pending: Vec<&String> = up.keys().filter(|s| !implemented.contains(s)).collect();

    println!("{} component families upstream, {} implemented", up.len(), up.len() - pending.len());
    let section = |title: &str, items: &[String]| {
        if !items.is_empty() {
            println!("\n{title}:");
            for i in items {
                println!("  {i}");
            }
        }
    };
    section("new upstream since last review", &new);
    section("spec updated since last review", &changed);
    section("in catalog but gone upstream", &gone.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    section("not implemented yet", &pending.iter().map(|s| s.to_string()).collect::<Vec<_>>());

    if !pending.is_empty() || !gone.is_empty() {
        return Err("catalog differs from upstream; update the component implementations and catalog".into());
    }
    if !accept && (!new.is_empty() || !changed.is_empty()) {
        return Err("upstream changed, review the pages above then run with --accept".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_pages_by_component_and_keeps_newest_date() {
        let xml = "<urlset><url><loc>https://m3.material.io/components/buttons/overview</loc><lastmod>2026-01-02</lastmod></url>\
                   <url><loc>https://m3.material.io/components/buttons/specs</loc><lastmod>2026-03-04</lastmod></url>\
                   <url><loc>https://m3.material.io/components/fab-menu</loc><lastmod>2025-05-13</lastmod></url>\
                   <url><loc>https://m3.material.io/components/all-buttons</loc><lastmod>2026-07-17</lastmod></url>\
                   <url><loc>https://m3.material.io/styles/color</loc><lastmod>2026-01-01</lastmod></url></urlset>";
        let map = parse_sitemap(xml);
        assert_eq!(map.len(), 2);
        assert_eq!(map["buttons"], "2026-03-04");
        assert_eq!(map["fab-menu"], "2025-05-13");
    }

    #[test]
    fn matching_review_dates_do_not_hide_missing_implementations() {
        let upstream = parse_sitemap(
            "<urlset><url><loc>https://m3.material.io/components/buttons/specs</loc><lastmod>2026-01-02</lastmod></url></urlset>",
        );
        for accept in [false, true] {
            assert!(audit(&upstream, &[], &upstream, accept).unwrap_err().contains("catalog differs"));
            assert!(audit(&upstream, &["buttons".into()], &upstream, accept).is_ok());
        }
    }
}
