//! Development tasks for material-gpui, run with `cargo xtask <task>`

mod features;
mod shared;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask <task>

tasks:
  tokens gen      regenerate crates/material-gpui/src/core/tokens/generated.rs from the sources pinned in xtask/tokens.lock
  tokens check    fail if generated.rs is out of date
  tokens pin      record the digest of the token sources after changing the commit in xtask/tokens.lock
  fonts build     build the embedded static fonts from the sources pinned in xtask/fonts.lock
  fonts check     fail if the embedded fonts differ from fonts.lock
  art build       build the gallery images from the public domain sources pinned in xtask/art.lock
  art check       fail if the gallery images differ from art.lock
  spec-audit      diff the component catalog against m3.material.io (--accept records review dates)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["tokens", rest @ ..] => features::tokens::run(rest),
        ["fonts", rest @ ..] => features::fonts::run(rest),
        ["art", rest @ ..] => features::art::run(rest),
        ["spec-audit", rest @ ..] => features::spec_audit::run(rest),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
