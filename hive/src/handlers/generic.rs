//! Generic Handlers
//!
//! Cross-platform command handlers available on all operating systems.

use anyhow::Result;
use serde_json::json;
use tracing::debug;

use crate::grains::collect_grains;

/// Handle ping request
pub fn ping_handler(_data: &[u8]) -> Result<Vec<u8>> {
    debug!("Handling ping");
    Ok(json!({"status": "pong"}).to_string().into_bytes())
}

/// Handle command execution request
pub fn execute_handler(data: &[u8]) -> Result<Vec<u8>> {
    // Parse command from data
    let request: serde_json::Value = serde_json::from_slice(data)?;

    let command = request["command"].as_str().unwrap_or("");
    let args: Vec<&str> = request["args"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    debug!(command = %command, args = ?args, "Executing command (sync)");

    // Synchronous execution for handler interface
    let output = std::process::Command::new(command)
        .args(&args)
        .output()?;

    let response = json!({
        "exit_code": output.status.code().unwrap_or(-1),
        "stdout": String::from_utf8_lossy(&output.stdout),
        "stderr": String::from_utf8_lossy(&output.stderr),
    });

    Ok(response.to_string().into_bytes())
}

/// Handle directory listing request
pub fn ls_handler(data: &[u8]) -> Result<Vec<u8>> {
    let request: serde_json::Value = serde_json::from_slice(data)?;
    let path = request["path"].as_str().unwrap_or(".");

    debug!(path = %path, "Listing directory");

    let mut entries = Vec::new();

    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let metadata = entry.metadata()?;

        entries.push(json!({
            "name": entry.file_name().to_string_lossy(),
            "path": entry.path().to_string_lossy(),
            "is_dir": metadata.is_dir(),
            "size": metadata.len(),
            "modified": metadata.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
        }));
    }

    let response = json!({
        "success": true,
        "path": path,
        "entries": entries,
    });

    Ok(response.to_string().into_bytes())
}

/// Handle system info request
pub fn sysinfo_handler(_data: &[u8]) -> Result<Vec<u8>> {
    debug!("Collecting system info");

    let grains = collect_grains();

    let response = json!({
        "success": true,
        "grains": grains,
    });

    Ok(response.to_string().into_bytes())
}

