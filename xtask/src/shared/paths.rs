use std::path::PathBuf;

/// Workspace root, resolved from this crate's manifest directory
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives inside the workspace").to_path_buf()
}
