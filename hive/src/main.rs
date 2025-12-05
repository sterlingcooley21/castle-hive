//! Hive Agent - Main Entry Point
//!
//! Rust agent for distributed command execution with Castle server.
//! Implements patterns from Sliver's beacon/session modes and Teleport's reconnection.

mod config;
mod grains;
mod handlers;
mod transport;

use std::time::Duration;

use anyhow::Result;
use tokio::sync::mpsc;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use crate::config::Config;
use crate::grains::collect_grains;
use crate::transport::HiveAgent;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(true)
        .with_thread_ids(true)
        .init();

    info!("Hive agent starting...");

    // Load configuration
    let config = Config::from_env();

    // Collect system grains
    let grains = collect_grains();
    info!(grains = ?grains, "System grains collected");

    // Create communication channels
    let (outgoing_tx, outgoing_rx) = mpsc::channel(100);
    let (incoming_tx, incoming_rx) = mpsc::channel(100);

    // Create and run agent
    let agent = HiveAgent::new(
        config.server_url.clone(),
        config.agent_id.clone(),
        Duration::from_secs(1),  // Initial backoff
        Duration::from_secs(60), // Max backoff
        grains,
    );

    // Spawn message handler
    let handler_task = tokio::spawn(async move {
        handlers::message_loop(incoming_rx, outgoing_tx).await
    });

    // Run agent (reconnects forever)
    agent.run(outgoing_rx, incoming_tx).await;

    handler_task.await?;

    Ok(())
}

// Notify systemd on Linux when compiled with systemd feature
#[cfg(all(target_os = "linux", feature = "systemd"))]
fn notify_systemd_ready() -> Result<()> {
    use sd_notify::NotifyState;

    sd_notify::notify(true, &[
        NotifyState::Ready,
        NotifyState::Status("Agent connected"),
    ])?;

    Ok(())
}

#[cfg(not(all(target_os = "linux", feature = "systemd")))]
fn notify_systemd_ready() -> Result<()> {
    Ok(())
}

