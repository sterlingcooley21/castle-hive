# Building Castle/Hive: A Distributed Command Execution Architecture

A Python "Castle" server coordinating Rust "Hive" agents requires patterns drawn from **MeshCentral's dual-layer authentication**, **Sliver's beacon/session modes**, **SaltStack's command distribution**, and **Teleport's NAT traversal**. This report provides concrete architectural patterns and code examples synthesized from these production systems.

## Server architecture: Python FastAPI WebSocket patterns

The Castle server should use FastAPI's WebSocket support with a production-ready connection manager. MeshCentral's pattern of multiplexing control messages (JSON) and data traffic (binary) on a single WebSocket proves highly efficient.

**Connection manager with agent tracking:**
```python
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from dataclasses import dataclass, field
from datetime import datetime
from typing import Dict, Optional
import asyncio

@dataclass
class AgentConnection:
    agent_id: str
    websocket: WebSocket
    connected_at: datetime = field(default_factory=datetime.utcnow)
    metadata: Dict = field(default_factory=dict)
    status: str = "connected"

class ConnectionManager:
    def __init__(self):
        self.connections: Dict[str, AgentConnection] = {}
        self.lock = asyncio.Lock()
        self.heartbeat_tasks: Dict[str, asyncio.Task] = {}
    
    async def connect(self, ws: WebSocket, agent_id: str, metadata: dict = None):
        await ws.accept()
        async with self.lock:
            # Handle reconnection - close existing
            if agent_id in self.connections:
                try:
                    await self.connections[agent_id].websocket.close()
                except Exception:
                    pass
            
            self.connections[agent_id] = AgentConnection(
                agent_id=agent_id, websocket=ws, metadata=metadata or {}
            )
            self.heartbeat_tasks[agent_id] = asyncio.create_task(
                self._heartbeat(agent_id)
            )
    
    async def send_command(self, agent_id: str, command: dict, timeout: float = 30.0) -> bool:
        if agent_id not in self.connections:
            return False
        try:
            await asyncio.wait_for(
                self.connections[agent_id].websocket.send_json(command),
                timeout=timeout
            )
            return True
        except Exception:
            await self.disconnect(agent_id)
            return False
```

**Pydantic message schemas** ensure type safety across the protocol:
```python
from pydantic import BaseModel, Field
from typing import Literal, Union, Optional
from enum import Enum
import uuid

class MessageType(str, Enum):
    COMMAND = "command"
    RESPONSE = "response"
    HEARTBEAT = "heartbeat"
    REGISTER = "register"

class CommandMessage(BaseModel):
    type: Literal[MessageType.COMMAND] = MessageType.COMMAND
    message_id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    command: str
    params: dict = {}
    timeout_seconds: int = 30

class ResponseMessage(BaseModel):
    type: Literal[MessageType.RESPONSE] = MessageType.RESPONSE
    request_id: str  # Original message_id
    status: Literal["success", "error", "pending"]
    data: Optional[dict] = None
    error: Optional[str] = None
```

## Agent architecture: Rust with tokio-tungstenite

Sliver's dual-mode architecture—**beacon mode** for stealth with periodic check-ins, **session mode** for real-time interaction—provides the optimal pattern for Hive agents.

**Persistent WebSocket client with exponential backoff:**
```rust
use tokio_tungstenite::{connect_async, tungstenite::Message};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::sync::mpsc;

pub struct HiveAgent {
    server_url: String,
    agent_id: String,
    initial_backoff: Duration,
    max_backoff: Duration,
}

impl HiveAgent {
    pub async fn run(&self, outgoing: mpsc::Receiver<Message>, incoming: mpsc::Sender<Message>) {
        let mut backoff = self.initial_backoff;
        
        loop {
            match self.connect_and_handle(&outgoing, &incoming).await {
                Ok(_) => {
                    backoff = self.initial_backoff; // Reset on clean disconnect
                }
                Err(e) => {
                    tracing::warn!("Connection failed: {}, retry in {:?}", e, backoff);
                    
                    // Jitter: add 0-1000ms randomness (Teleport pattern)
                    let jitter = Duration::from_millis(rand::random::<u64>() % 1000);
                    tokio::time::sleep(backoff + jitter).await;
                    backoff = std::cmp::min(backoff * 2, self.max_backoff);
                }
            }
        }
    }

    async fn connect_and_handle(&self, /* ... */) -> Result<(), Error> {
        let (ws_stream, _) = connect_async(&self.server_url).await?;
        let (mut write, mut read) = ws_stream.split();
        
        let mut heartbeat = tokio::time::interval(Duration::from_secs(30));
        
        loop {
            tokio::select! {
                Some(msg) = outgoing_rx.recv() => {
                    write.send(msg).await?;
                }
                Some(msg_result) = read.next() => {
                    match msg_result? {
                        Message::Ping(data) => write.send(Message::Pong(data)).await?,
                        Message::Text(text) => incoming_tx.send(Message::Text(text)).await?,
                        Message::Close(_) => return Ok(()),
                        _ => {}
                    }
                }
                _ = heartbeat.tick() => {
                    write.send(Message::Ping(vec![])).await?;
                }
            }
        }
    }
}
```

**Beacon mode with jitter** (from Sliver's implementation):
```rust
fn calculate_beacon_sleep(interval: Duration, jitter: Duration) -> Duration {
    let jitter_ms = if jitter.as_millis() > 0 {
        rand::thread_rng().gen_range(0..jitter.as_millis() as u64)
    } else { 0 };
    interval + Duration::from_millis(jitter_ms)
}

async fn beacon_loop(&mut self) {
    loop {
        let sleep_duration = calculate_beacon_sleep(self.interval, self.jitter);
        tokio::time::sleep(sleep_duration).await;
        
        // Check in: send pending results, receive queued commands
        let tasks = self.check_in().await;
        for task in tasks {
            self.execute_task(task).await;
        }
    }
}
```

## Communication protocol: Envelope-based messaging

Sliver's **protobuf envelope pattern** with length-prefix framing provides the most robust message format:

```protobuf
// schemas/proto/messages.proto
syntax = "proto3";
package hive.v1;

message Envelope {
    uint64 id = 1;           // Request/response correlation
    uint32 type = 2;         // Message type discriminator
    bytes data = 3;          // Serialized inner message
    bool unknown_type = 4;   // Forward compatibility
}

message AgentRegistration {
    string agent_id = 1;
    string hostname = 2;
    string os = 3;
    string arch = 4;
    map<string, string> grains = 5;  // System facts (SaltStack pattern)
}

message CommandRequest {
    string command = 1;
    repeated string args = 2;
    int32 timeout_secs = 3;
    map<string, string> env = 4;
}

message CommandResponse {
    int32 exit_code = 1;
    bytes stdout = 2;
    bytes stderr = 3;
    bool timed_out = 4;
}
```

**Length-prefix framing** for reliable message boundaries:
```rust
// Rust: Write envelope with length prefix
async fn write_envelope<W: AsyncWriteExt + Unpin>(
    writer: &mut W, envelope: &Envelope
) -> Result<(), Error> {
    let data = envelope.encode_to_vec();
    let len = (data.len() as u32).to_le_bytes();
    writer.write_all(&len).await?;
    writer.write_all(&data).await?;
    Ok(())
}

// Rust: Read length-prefixed envelope
async fn read_envelope<R: AsyncReadExt + Unpin>(
    reader: &mut R
) -> Result<Envelope, Error> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;
    
    let mut data = vec![0u8; len];
    reader.read_exact(&mut data).await?;
    Envelope::decode(&data[..]).map_err(Into::into)
}
```

## Authentication patterns: mTLS with certificate-embedded authorization

Teleport's certificate-based authentication provides the strongest security model. Key insight: embed **authorization data directly in certificate extensions**.

**Certificate hierarchy:**
```
Castle Root CA (ECDSA P-256)
├── Server Certificate (signs responses)
└── Agent Certificates (per-agent, short TTL: 1-24 hours)
    └── Extensions contain: agent_id, roles, cluster, generation_counter
```

**MeshCentral's dual-layer pattern** allows certificate rotation without agent updates:
```
Layer 1: TLS (standard web cert, can rotate freely)
Layer 2: Agent auth (long-lived, stored ServerID hash)
```

**First-message authentication for WebSocket** (when mTLS isn't available):
```python
@app.websocket("/ws/agent")
async def agent_endpoint(websocket: WebSocket):
    await websocket.accept()
    
    try:
        auth_data = await asyncio.wait_for(websocket.receive_json(), timeout=10.0)
        if auth_data.get("type") != "authenticate":
            await websocket.close(code=1008)
            return
        
        payload = jwt.decode(auth_data["token"], SECRET_KEY, algorithms=["HS256"])
        agent_id = payload["agent_id"]
        
        await websocket.send_json({"type": "authenticated", "agent_id": agent_id})
        await manager.connect(websocket, agent_id, payload)
        
        # Main message loop
        while True:
            data = await websocket.receive_json()
            await process_message(agent_id, data)
    except asyncio.TimeoutError:
        await websocket.close(code=1008)
```

## System facts collection: SaltStack grains pattern

Agents should collect **grains** (system facts) at startup and report them during registration:

```rust
use sysinfo::{System, SystemExt, CpuExt};
use std::collections::HashMap;

fn collect_grains() -> HashMap<String, String> {
    let mut sys = System::new_all();
    sys.refresh_all();
    
    let mut grains = HashMap::new();
    grains.insert("kernel".into(), std::env::consts::OS.into());
    grains.insert("arch".into(), std::env::consts::ARCH.into());
    grains.insert("hostname".into(), hostname::get().unwrap().to_string_lossy().into());
    grains.insert("cpu_count".into(), sys.cpus().len().to_string());
    grains.insert("mem_total_mb".into(), (sys.total_memory() / 1024 / 1024).to_string());
    
    #[cfg(target_os = "linux")]
    {
        if let Ok(release) = std::fs::read_to_string("/etc/os-release") {
            // Parse ID, VERSION_ID from os-release
        }
    }
    
    grains
}
```

## Command handler registration with platform-specific handlers

Sliver's pattern of **platform-specific handler maps** translates cleanly to Rust:

```rust
type Handler = fn(&[u8]) -> Result<Vec<u8>, Error>;

lazy_static! {
    static ref HANDLERS: HashMap<u32, Handler> = {
        let mut m = HashMap::new();
        m.insert(MSG_PING, ping_handler as Handler);
        m.insert(MSG_EXECUTE, execute_handler as Handler);
        m.insert(MSG_LS, ls_handler as Handler);
        
        #[cfg(target_os = "windows")]
        {
            m.insert(MSG_REGISTRY, registry_handler as Handler);
            m.insert(MSG_SERVICE, service_handler as Handler);
        }
        
        #[cfg(target_os = "linux")]
        m.insert(MSG_SYSTEMCTL, systemctl_handler as Handler);
        
        m
    };
}

fn dispatch(envelope: &Envelope) -> Result<Envelope, Error> {
    if let Some(handler) = HANDLERS.get(&envelope.msg_type) {
        let response_data = handler(&envelope.data)?;
        Ok(Envelope {
            id: envelope.id,
            msg_type: envelope.msg_type,
            data: response_data,
            unknown_type: false,
        })
    } else {
        Ok(Envelope { unknown_type: true, ..Default::default() })
    }
}
```

## Boot persistence across platforms

**Linux systemd service** (production-hardened):
```ini
[Unit]
Description=Hive Agent
After=network-online.target
Wants=network-online.target

[Service]
Type=notify
ExecStart=/opt/hive/bin/hive-agent
Restart=always
RestartSec=10
WatchdogSec=30

# Security hardening
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths=/var/lib/hive

[Install]
WantedBy=multi-user.target
```

**Rust systemd integration:**
```rust
use sd_notify::NotifyState;

#[tokio::main]
async fn main() -> Result<(), Error> {
    init_logging();  // Use tracing-journald when JOURNAL_STREAM is set
    
    initialize_agent().await?;
    
    // Notify systemd we're ready
    sd_notify::notify(true, &[
        NotifyState::Ready,
        NotifyState::Status("Agent connected"),
    ])?;
    
    // Main loop with watchdog
    let watchdog_interval = std::env::var("WATCHDOG_USEC")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|usec| Duration::from_micros(usec / 2));
    
    run_with_watchdog(watchdog_interval).await
}
```

**macOS launchd plist:**
```xml
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>Label</key><string>com.example.hive-agent</string>
    <key>ProgramArguments</key>
    <array><string>/usr/local/bin/hive-agent</string></array>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key><true/>
</dict>
</plist>
```

## Automated deployment with cloud-init

```yaml
#cloud-config
packages: [curl]

write_files:
  - path: /etc/systemd/system/hive-agent.service
    content: |
      [Unit]
      Description=Hive Agent
      After=network-online.target
      [Service]
      Type=notify
      ExecStart=/opt/hive/bin/hive-agent
      Restart=always
      [Install]
      WantedBy=multi-user.target

runcmd:
  - mkdir -p /opt/hive/bin
  - curl -sSL https://releases.example.com/hive/latest/hive-agent-linux-amd64 -o /opt/hive/bin/hive-agent
  - chmod +x /opt/hive/bin/hive-agent
  - systemctl enable --now hive-agent

phone_home:
  url: https://castle.example.com/api/v1/register/${instance_id}
  post: [instance_id, hostname, pub_key_ed25519]
```

## Monorepo structure for Castle (Python) and Hive (Rust)

```
castle-hive/
├── schemas/
│   ├── proto/messages.proto        # Shared message definitions
│   └── generated/
│       ├── python/messages_pb2.py
│       └── rust/messages.rs
├── castle/                         # Python server
│   ├── src/castle/
│   │   ├── __init__.py
│   │   ├── main.py
│   │   ├── connection_manager.py
│   │   └── handlers/
│   ├── tests/
│   └── pyproject.toml
├── hive/                           # Rust agent
│   ├── src/
│   │   ├── main.rs
│   │   ├── transport.rs
│   │   ├── handlers/
│   │   │   ├── mod.rs
│   │   │   ├── generic.rs
│   │   │   └── platform_linux.rs
│   │   └── grains.rs
│   ├── Cargo.toml
│   └── build.rs                    # Protobuf generation
├── Cargo.toml                      # Workspace config
├── pyproject.toml                  # uv workspace
└── Makefile
```

**Root Cargo.toml:**
```toml
[workspace]
resolver = "2"
members = ["hive"]

[workspace.dependencies]
tokio = { version = "1.35", features = ["full"] }
tokio-tungstenite = { version = "0.24", features = ["rustls-tls-native-roots"] }
prost = "0.12"
serde = { version = "1.0", features = ["derive"] }
```

## Cross-compilation for multi-platform agents

```bash
# Using cross (recommended)
cargo install cross
cross build --target x86_64-unknown-linux-musl --release
cross build --target aarch64-unknown-linux-musl --release
cross build --target x86_64-pc-windows-gnu --release
```

**Cargo.toml for static linking:**
```toml
[target.'cfg(target_env = "musl")'.dependencies]
openssl = { version = "0.10", features = ["vendored"] }

# Or prefer rustls to avoid OpenSSL entirely
[dependencies]
tokio-tungstenite = { version = "0.24", features = ["rustls-tls-native-roots"] }
```

## Key architectural decisions

The synthesized architecture combines the strongest patterns from each system:

- **MeshCentral**: Hybrid binary/JSON protocol on single WebSocket, dual-layer auth allowing certificate rotation
- **Sliver**: Envelope-based protobuf messaging, beacon/session dual modes, platform-specific handler registration  
- **SaltStack**: Grains for system fact collection, job ID tracking with `YYYYMMDDHHMMSS` format
- **Teleport**: Certificate extensions for authorization, exponential backoff with half-jitter, reverse tunnel for NAT traversal

The most critical implementation detail is **proper reconnection handling**: all four systems implement exponential backoff with jitter to prevent thundering herd on server recovery. Teleport's formula—`delay * 2^attempts` with half-jitter capped at 8 seconds—provides the optimal balance between quick recovery and server protection.