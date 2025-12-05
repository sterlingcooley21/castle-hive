//! System Grains Collection
//!
//! Collects system facts (grains) at startup using the SaltStack pattern.

use std::collections::HashMap;

use sysinfo::System;
use tracing::debug;

/// Collect system grains (facts) about the current system.
pub fn collect_grains() -> HashMap<String, String> {
    let mut sys = System::new_all();
    sys.refresh_all();

    let mut grains = HashMap::new();

    // Basic system info
    grains.insert("kernel".into(), std::env::consts::OS.into());
    grains.insert("arch".into(), std::env::consts::ARCH.into());
    grains.insert("family".into(), std::env::consts::FAMILY.into());

    // Hostname
    if let Ok(hostname) = hostname::get() {
        grains.insert("hostname".into(), hostname.to_string_lossy().into());
    }

    // CPU info
    grains.insert("cpu_count".into(), sys.cpus().len().to_string());
    if let Some(cpu) = sys.cpus().first() {
        grains.insert("cpu_brand".into(), cpu.brand().into());
    }

    // Memory info (in MB)
    grains.insert(
        "mem_total_mb".into(),
        (sys.total_memory() / 1024 / 1024).to_string(),
    );
    grains.insert(
        "mem_available_mb".into(),
        (sys.available_memory() / 1024 / 1024).to_string(),
    );

    // OS-specific grains
    #[cfg(target_os = "linux")]
    collect_linux_grains(&mut grains);

    #[cfg(target_os = "macos")]
    collect_macos_grains(&mut grains);

    #[cfg(target_os = "windows")]
    collect_windows_grains(&mut grains);

    debug!(grain_count = grains.len(), "Grains collected");

    grains
}

#[cfg(target_os = "linux")]
fn collect_linux_grains(grains: &mut HashMap<String, String>) {
    // Parse /etc/os-release for distribution info
    if let Ok(content) = std::fs::read_to_string("/etc/os-release") {
        for line in content.lines() {
            if let Some((key, value)) = line.split_once('=') {
                let value = value.trim_matches('"');
                match key {
                    "ID" => {
                        grains.insert("os_id".into(), value.into());
                    }
                    "VERSION_ID" => {
                        grains.insert("os_version".into(), value.into());
                    }
                    "PRETTY_NAME" => {
                        grains.insert("os_pretty_name".into(), value.into());
                    }
                    _ => {}
                }
            }
        }
    }

    // Check for systemd
    if std::path::Path::new("/run/systemd/system").exists() {
        grains.insert("init_system".into(), "systemd".into());
    }

    // Check for container environment
    if std::path::Path::new("/.dockerenv").exists() {
        grains.insert("container".into(), "docker".into());
    } else if std::env::var("KUBERNETES_SERVICE_HOST").is_ok() {
        grains.insert("container".into(), "kubernetes".into());
    }
}

#[cfg(target_os = "macos")]
fn collect_macos_grains(grains: &mut HashMap<String, String>) {
    grains.insert("os_id".into(), "macos".into());

    // Get macOS version using sw_vers
    if let Ok(output) = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
    {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            grains.insert("os_version".into(), version);
        }
    }
}

#[cfg(target_os = "windows")]
fn collect_windows_grains(grains: &mut HashMap<String, String>) {
    grains.insert("os_id".into(), "windows".into());

    // Windows version info would go here
    // Could use winapi or windows crate for detailed info
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn collect_linux_grains(_grains: &mut HashMap<String, String>) {}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn collect_macos_grains(_grains: &mut HashMap<String, String>) {}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn collect_windows_grains(_grains: &mut HashMap<String, String>) {}

