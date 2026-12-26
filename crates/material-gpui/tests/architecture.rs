//! Enforces the dependency direction described in AGENTS.md:
//! `core` <- `platform` / `shared` <- `features`, and features only use each other's re-exports

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn violations(layer: &str, forbidden: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for file in rust_files(&src().join(layer)) {
        let text = fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for f in forbidden {
                if code.contains(f) {
                    found.push(format!("{}:{}: uses {f}", file.display(), n + 1));
                }
            }
        }
    }
    found
}

#[test]
fn core_depends_on_nothing_inside_the_crate() {
    let v = violations("core", &["crate::platform", "crate::shared", "crate::features", "super::super::"]);
    assert!(v.is_empty(), "{}", v.join("\n"));
}

#[test]
fn platform_and_shared_do_not_use_features() {
    let mut v = violations("platform", &["crate::features", "crate::shared"]);
    v.extend(violations("shared", &["crate::features", "crate::platform"]));
    assert!(v.is_empty(), "{}", v.join("\n"));
}

#[test]
fn features_use_each_other_only_through_reexports() {
    let mut v = Vec::new();
    for file in rust_files(&src().join("features")) {
        let text = fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let mut rest = code;
            while let Some(i) = rest.find("crate::features::") {
                let tail = &rest[i + "crate::features::".len()..];
                let mut parts = tail.split("::");
                let _feature = parts.next();
                // A second lowercase segment is a private submodule, e.g. `button::style`
                if let Some(next) = parts.next()
                    && next.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                {
                    v.push(format!(
                        "{}:{}: reaches into crate::features::{}",
                        file.display(),
                        n + 1,
                        tail.split([' ', ';', ',', '}']).next().unwrap_or("")
                    ));
                }
                rest = tail;
            }
        }
    }
    assert!(v.is_empty(), "{}", v.join("\n"));
}

/// `const NAME: f32 | ColorRole | ShapeKey | TypeRole` at the top level of a line
fn is_style_const(line: &str) -> bool {
    let rest = line.strip_prefix("pub ").unwrap_or(line);
    let Some(rest) = rest.strip_prefix("const ") else { return false };
    let Some((_, ty)) = rest.split_once(": ") else { return false };
    ["f32", "ColorRole", "ShapeKey", "TypeRole"].iter().any(|t| ty.strip_prefix(t).is_some_and(|r| r.starts_with(' ')))
}

/// A `px(..)` call with a non-zero number literal, e.g. `px(8.0)`
fn has_pixel_literal(code: &str) -> bool {
    let mut rest = code;
    while let Some(i) = rest.find("px(") {
        let arg = &rest[i + 3..];
        let number: String = arg.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if arg[number.len()..].starts_with(')') && number.parse::<f32>().is_ok_and(|v| v != 0.0) {
            return true;
        }
        rest = arg;
    }
    false
}

#[test]
fn component_sizes_and_colors_live_in_style_modules() {
    let mut v = Vec::new();
    for file in rust_files(&src().join("features")) {
        if file.file_name().is_some_and(|n| n == "style.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            if is_style_const(line) {
                v.push(format!("{}:{}: style constant outside style.rs", file.display(), n + 1));
            }
            if has_pixel_literal(line.split("//").next().unwrap_or("")) {
                v.push(format!("{}:{}: pixel literal, name it in style.rs", file.display(), n + 1));
            }
        }
    }
    assert!(v.is_empty(), "{}", v.join("\n"));
}

#[test]
fn style_checks_recognise_violations() {
    assert!(is_style_const("pub const SIDE_PADDING: f32 = 16.0;"));
    assert!(is_style_const("const ICON: ColorRole = ColorRole::Primary;"));
    assert!(!is_style_const("const MONTHS: [&str; 12] = [];"));
    assert!(!is_style_const("    const LOCAL: f32 = 1.0;"));
    assert!(has_pixel_literal(".gap(px(8.0))"));
    assert!(!has_pixel_literal(".left(px(0.0)).w(px(width))"));
}
