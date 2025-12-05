# Castle/Hive

A distributed command execution architecture featuring a Python **Castle** server coordinating Rust **Hive** agents.

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      Castle Server                          │
│                   (Python / FastAPI)                        │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐ │
│  │ WebSocket   │  │ Connection  │  │   Message           │ │
│  │ Endpoints   │──│ Manager     │──│   Handlers          │ │
│  └─────────────┘  └─────────────┘  └─────────────────────┘ │
│                          │                                  │
└──────────────────────────┼──────────────────────────────────┘
                           │ WebSocket
         ┌─────────────────┼─────────────────┐
         │                 │                 │
         ▼                 ▼                 ▼
┌─────────────────┐ ┌─────────────────┐ ┌─────────────────┐
│   Hive Agent    │ │   Hive Agent    │ │   Hive Agent    │
│   (Rust)        │ │   (Rust)        │ │   (Rust)        │
│                 │ │                 │ │                 │
│ • Linux x86_64  │ │ • Linux arm64   │ │ • Windows       │
│ • systemd       │ │ • Kubernetes    │ │ • Registry      │
└─────────────────┘ └─────────────────┘ └─────────────────┘
```

## Key Patterns

This architecture synthesizes patterns from production systems:

- **MeshCentral**: Hybrid binary/JSON protocol, dual-layer authentication
- **Sliver**: Envelope-based messaging, beacon/session dual modes
- **SaltStack**: Grains for system facts, job ID tracking
- **Teleport**: Certificate extensions, exponential backoff with jitter

## Project Structure

```
castle-hive/
├── schemas/
│   ├── proto/messages.proto        # Shared protobuf definitions
│   └── generated/                  # Generated code
├── castle/                         # Python server
│   ├── src/castle/
│   │   ├── main.py                # FastAPI application
│   │   ├── connection_manager.py  # Agent connection tracking
│   │   ├── schemas.py             # Pydantic message models
│   │   └── handlers/              # Message handlers
│   └── tests/
├── hive/                           # Rust agent
│   ├── src/
│   │   ├── main.rs                # Agent entry point
│   │   ├── transport.rs           # WebSocket client
│   │   ├── grains.rs              # System facts collection
│   │   └── handlers/              # Command handlers
│   └── Cargo.toml
├── Cargo.toml                      # Rust workspace
├── pyproject.toml                  # Python workspace (uv)
└── Makefile
```

## Quick Start

### Prerequisites

- Python 3.11+
- Rust 1.70+
- [uv](https://github.com/astral-sh/uv) (Python package manager)
- protobuf compiler (for proto generation)

### Castle Server (Python)

```bash
# Install dependencies
cd castle
uv sync

# Run server
uv run python -m castle.main

# Or use the Makefile
make dev
```

### Hive Agent (Rust)

```bash
# Build agent
cargo build --package hive --release

# Run agent
HIVE_SERVER_URL=ws://localhost:8000/ws/agent ./target/release/hive

# Or use the Makefile
make hive
```

### Cross-Compilation

```bash
# Install cross
cargo install cross

# Build for multiple platforms
make hive-all
```

## Configuration

### Castle Server

Environment variables (prefix: `CASTLE_`):

| Variable | Default | Description |
|----------|---------|-------------|
| `CASTLE_HOST` | `0.0.0.0` | Bind address |
| `CASTLE_PORT` | `8000` | Bind port |
| `CASTLE_DEBUG` | `false` | Enable debug mode |
| `CASTLE_SECRET_KEY` | - | JWT signing key |

### Hive Agent

Environment variables (prefix: `HIVE_`):

| Variable | Default | Description |
|----------|---------|-------------|
| `HIVE_SERVER_URL` | `ws://localhost:8000/ws/agent` | Castle server URL |
| `HIVE_AGENT_ID` | auto-generated | Unique agent ID |
| `HIVE_BEACON_INTERVAL` | `60` | Beacon interval (seconds) |
| `HIVE_HEARTBEAT_INTERVAL` | `30` | Heartbeat interval (seconds) |

## Development

```bash
# Format code
make fmt

# Lint code
make lint

# Run tests
make test

# Generate protobuf code
make proto

# Clean build artifacts
make clean
```

## License

MIT

