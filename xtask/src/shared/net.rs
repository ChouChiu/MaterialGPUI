use std::process::Command;

/// Download `url` with the system curl, which honours the proxy environment variables
///
/// Sends a descriptive user agent, as the Wikimedia download policy asks
pub fn curl(url: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--retry", "3", "-m", "300", "-A", "material-gpui-xtask", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("curl {url}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}
