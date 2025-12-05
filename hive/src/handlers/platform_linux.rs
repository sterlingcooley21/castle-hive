//! Linux-Specific Handlers
//!
//! Handlers for Linux-specific functionality like systemd.

use anyhow::Result;
use serde_json::json;
use tracing::debug;

/// Handle systemctl commands
pub fn systemctl_handler(data: &[u8]) -> Result<Vec<u8>> {
    let request: serde_json::Value = serde_json::from_slice(data)?;

    let action = request["action"].as_str().unwrap_or("status");
    let unit = request["unit"].as_str().unwrap_or("");

    debug!(action = %action, unit = %unit, "Systemctl operation");

    let output = std::process::Command::new("systemctl")
        .arg(action)
        .arg(unit)
        .output()?;

    let response = json!({
        "success": output.status.success(),
        "exit_code": output.status.code().unwrap_or(-1),
        "stdout": String::from_utf8_lossy(&output.stdout),
        "stderr": String::from_utf8_lossy(&output.stderr),
        "action": action,
        "unit": unit,
    });

    Ok(response.to_string().into_bytes())
}

/// Get systemd service status
pub fn get_service_status(unit: &str) -> Result<ServiceStatus> {
    let output = std::process::Command::new("systemctl")
        .args(["show", unit, "--property=ActiveState,SubState,MainPID"])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut status = ServiceStatus::default();

    for line in stdout.lines() {
        if let Some((key, value)) = line.split_once('=') {
            match key {
                "ActiveState" => status.active_state = value.to_string(),
                "SubState" => status.sub_state = value.to_string(),
                "MainPID" => status.main_pid = value.parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    Ok(status)
}

/// Systemd service status
#[derive(Debug, Default)]
pub struct ServiceStatus {
    pub active_state: String,
    pub sub_state: String,
    pub main_pid: u32,
}

/// Check if running under systemd
pub fn is_systemd() -> bool {
    std::path::Path::new("/run/systemd/system").exists()
}

/// Get journald logs for a unit
pub fn get_journal_logs(unit: &str, lines: usize) -> Result<String> {
    let output = std::process::Command::new("journalctl")
        .args(["-u", unit, "-n", &lines.to_string(), "--no-pager"])
        .output()?;

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

