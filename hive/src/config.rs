//! Agent Configuration
//!
//! Environment-based configuration for the Hive agent.

use std::env;

/// Agent configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// Castle server WebSocket URL
    pub server_url: String,

    /// Unique agent identifier
    pub agent_id: String,

    /// Beacon interval in seconds (for beacon mode)
    pub beacon_interval_secs: u64,

    /// Beacon jitter in seconds
    pub beacon_jitter_secs: u64,

    /// Heartbeat interval in seconds
    pub heartbeat_interval_secs: u64,

    /// Command execution timeout in seconds
    pub command_timeout_secs: u64,
}

impl Config {
    /// Load configuration from environment variables.
    pub fn from_env() -> Self {
        Self {
            server_url: env::var("HIVE_SERVER_URL")
                .unwrap_or_else(|_| "ws://localhost:8000/ws/agent".to_string()),

            agent_id: env::var("HIVE_AGENT_ID")
                .unwrap_or_else(|_| generate_agent_id()),

            beacon_interval_secs: env::var("HIVE_BEACON_INTERVAL")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),

            beacon_jitter_secs: env::var("HIVE_BEACON_JITTER")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),

            heartbeat_interval_secs: env::var("HIVE_HEARTBEAT_INTERVAL")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),

            command_timeout_secs: env::var("HIVE_COMMAND_TIMEOUT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(300),
        }
    }
}

/// Generate a unique agent ID based on hostname and random suffix.
fn generate_agent_id() -> String {
    let hostname = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let suffix: u32 = rand::random::<u32>() % 10000;

    format!("{}-{:04}", hostname, suffix)
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env()
    }
}

