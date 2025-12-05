//! Message Handlers
//!
//! Process incoming commands from Castle server.

mod generic;

#[cfg(target_os = "linux")]
mod platform_linux;

use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, error, info, warn};

pub use generic::*;

#[cfg(target_os = "linux")]
pub use platform_linux::*;

/// Message type constants
pub const MSG_PING: u32 = 5;
pub const MSG_COMMAND: u32 = 3;
pub const MSG_EXECUTE: u32 = 10;
pub const MSG_LS: u32 = 11;
pub const MSG_FILE_READ: u32 = 12;
pub const MSG_FILE_WRITE: u32 = 13;
pub const MSG_SYSINFO: u32 = 14;

#[cfg(target_os = "linux")]
pub const MSG_SYSTEMCTL: u32 = 100;

#[cfg(target_os = "windows")]
pub const MSG_REGISTRY: u32 = 200;
#[cfg(target_os = "windows")]
pub const MSG_SERVICE: u32 = 201;

/// Handler function type
pub type Handler = fn(&[u8]) -> Result<Vec<u8>>;

/// Get the handler map for this platform
pub fn get_handlers() -> HashMap<u32, Handler> {
    let mut handlers: HashMap<u32, Handler> = HashMap::new();

    // Generic handlers (all platforms)
    handlers.insert(MSG_PING, generic::ping_handler);
    handlers.insert(MSG_EXECUTE, generic::execute_handler);
    handlers.insert(MSG_LS, generic::ls_handler);
    handlers.insert(MSG_SYSINFO, generic::sysinfo_handler);

    // Platform-specific handlers
    #[cfg(target_os = "linux")]
    {
        handlers.insert(MSG_SYSTEMCTL, platform_linux::systemctl_handler);
    }

    handlers
}

/// Main message processing loop
pub async fn message_loop(
    mut incoming_rx: mpsc::Receiver<Message>,
    outgoing_tx: mpsc::Sender<Message>,
) -> Result<()> {
    let handlers = get_handlers();

    while let Some(msg) = incoming_rx.recv().await {
        match msg {
            Message::Text(text) => {
                match process_json_message(&text, &handlers).await {
                    Ok(Some(response)) => {
                        if let Err(e) = outgoing_tx.send(Message::Text(response)).await {
                            error!(error = %e, "Failed to send response");
                        }
                    }
                    Ok(None) => {
                        debug!("Message processed, no response needed");
                    }
                    Err(e) => {
                        error!(error = %e, "Error processing message");
                    }
                }
            }
            Message::Binary(data) => {
                debug!(len = data.len(), "Received binary message");
                // TODO: Handle protobuf envelope messages
            }
            _ => {}
        }
    }

    Ok(())
}

/// Process a JSON message and return optional response
async fn process_json_message(
    text: &str,
    _handlers: &HashMap<u32, Handler>,
) -> Result<Option<String>> {
    let msg: Value = serde_json::from_str(text)?;

    let msg_type = msg["type"].as_str().unwrap_or("");

    match msg_type {
        "ping" => {
            debug!("Received ping");
            Ok(Some(serde_json::json!({"type": "pong"}).to_string()))
        }
        "command" => {
            let command = msg["command"].as_str().unwrap_or("");
            let args: Vec<String> = msg["args"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            info!(command = %command, args = ?args, "Executing command");

            let result = execute_command(command, &args).await?;

            let response = serde_json::json!({
                "type": "response",
                "request_id": msg["message_id"],
                "status": if result.exit_code == 0 { "success" } else { "error" },
                "exit_code": result.exit_code,
                "stdout": result.stdout,
                "stderr": result.stderr,
                "duration_ms": result.duration_ms,
            });

            Ok(Some(response.to_string()))
        }
        _ => {
            warn!(msg_type = %msg_type, "Unknown message type");
            Ok(None)
        }
    }
}

/// Command execution result
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

/// Execute a shell command
pub async fn execute_command(command: &str, args: &[String]) -> Result<CommandResult> {
    use std::process::Stdio;
    use std::time::Instant;
    use tokio::process::Command;

    let start = Instant::now();

    let output = Command::new(command)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await?;

    let duration = start.elapsed();

    Ok(CommandResult {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        duration_ms: duration.as_millis() as u64,
    })
}

