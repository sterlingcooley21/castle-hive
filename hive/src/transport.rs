//! WebSocket Transport Layer
//!
//! Persistent WebSocket client with exponential backoff reconnection.
//! Based on patterns from Sliver and Teleport.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{debug, error, info, warn};

/// Hive agent WebSocket client.
pub struct HiveAgent {
    server_url: String,
    agent_id: String,
    initial_backoff: Duration,
    max_backoff: Duration,
    grains: HashMap<String, String>,
}

impl HiveAgent {
    /// Create a new Hive agent.
    pub fn new(
        server_url: String,
        agent_id: String,
        initial_backoff: Duration,
        max_backoff: Duration,
        grains: HashMap<String, String>,
    ) -> Self {
        Self {
            server_url,
            agent_id,
            initial_backoff,
            max_backoff,
            grains,
        }
    }

    /// Run the agent, reconnecting forever on disconnection.
    pub async fn run(
        &self,
        mut outgoing_rx: mpsc::Receiver<Message>,
        incoming_tx: mpsc::Sender<Message>,
    ) {
        let mut backoff = self.initial_backoff;

        loop {
            info!(url = %self.server_url, "Connecting to Castle server...");

            match self.connect_and_handle(&mut outgoing_rx, &incoming_tx).await {
                Ok(_) => {
                    info!("Clean disconnect, resetting backoff");
                    backoff = self.initial_backoff;
                }
                Err(e) => {
                    warn!(
                        error = %e,
                        backoff_secs = backoff.as_secs(),
                        "Connection failed, will retry"
                    );

                    // Jitter: add 0-1000ms randomness (Teleport pattern)
                    let jitter = Duration::from_millis(rand::random::<u64>() % 1000);
                    tokio::time::sleep(backoff + jitter).await;

                    // Exponential backoff with cap
                    backoff = std::cmp::min(backoff * 2, self.max_backoff);
                }
            }
        }
    }

    /// Connect to server and handle messages until disconnection.
    async fn connect_and_handle(
        &self,
        outgoing_rx: &mut mpsc::Receiver<Message>,
        incoming_tx: &mpsc::Sender<Message>,
    ) -> Result<()> {
        let (ws_stream, _) = connect_async(&self.server_url).await?;
        let (mut write, mut read) = ws_stream.split();

        info!(agent_id = %self.agent_id, "Connected to Castle server");

        // Send registration message
        let register_msg = json!({
            "type": "register",
            "agent_id": &self.agent_id,
            "hostname": self.grains.get("hostname").unwrap_or(&"unknown".to_string()),
            "os": self.grains.get("kernel").unwrap_or(&"unknown".to_string()),
            "arch": self.grains.get("arch").unwrap_or(&"unknown".to_string()),
            "grains": &self.grains,
        });

        write
            .send(Message::Text(register_msg.to_string()))
            .await?;

        // Wait for registration acknowledgment
        if let Some(msg_result) = read.next().await {
            match msg_result? {
                Message::Text(text) => {
                    let response: serde_json::Value = serde_json::from_str(&text)?;
                    if response["type"] == "registered" {
                        info!("Registration acknowledged by server");
                    } else {
                        return Err(anyhow!("Unexpected response: {:?}", response));
                    }
                }
                Message::Close(_) => return Ok(()),
                _ => {}
            }
        }

        // Heartbeat interval
        let mut heartbeat = tokio::time::interval(Duration::from_secs(30));

        // Main message loop
        loop {
            tokio::select! {
                // Handle outgoing messages
                Some(msg) = outgoing_rx.recv() => {
                    debug!("Sending message to server");
                    write.send(msg).await?;
                }

                // Handle incoming messages
                Some(msg_result) = read.next() => {
                    match msg_result? {
                        Message::Ping(data) => {
                            debug!("Received ping, sending pong");
                            write.send(Message::Pong(data)).await?;
                        }
                        Message::Text(text) => {
                            debug!(text = %text, "Received message");
                            incoming_tx.send(Message::Text(text)).await
                                .map_err(|e| anyhow!("Channel send error: {}", e))?;
                        }
                        Message::Binary(data) => {
                            debug!(len = data.len(), "Received binary message");
                            incoming_tx.send(Message::Binary(data)).await
                                .map_err(|e| anyhow!("Channel send error: {}", e))?;
                        }
                        Message::Close(frame) => {
                            info!(frame = ?frame, "Server closed connection");
                            return Ok(());
                        }
                        Message::Pong(_) => {
                            debug!("Received pong");
                        }
                        _ => {}
                    }
                }

                // Send heartbeat
                _ = heartbeat.tick() => {
                    let heartbeat_msg = json!({
                        "type": "heartbeat",
                        "status": "healthy",
                    });
                    debug!("Sending heartbeat");
                    write.send(Message::Text(heartbeat_msg.to_string())).await?;
                }
            }
        }
    }
}

/// Calculate beacon sleep duration with jitter (Sliver pattern).
pub fn calculate_beacon_sleep(interval: Duration, jitter: Duration) -> Duration {
    let jitter_ms = if jitter.as_millis() > 0 {
        rand::random::<u64>() % jitter.as_millis() as u64
    } else {
        0
    };
    interval + Duration::from_millis(jitter_ms)
}

