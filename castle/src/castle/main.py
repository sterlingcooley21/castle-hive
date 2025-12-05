"""
Castle Server - Main Entry Point

FastAPI WebSocket server for coordinating Hive agents.
"""

import asyncio
from contextlib import asynccontextmanager
from typing import AsyncGenerator

import structlog
import uvicorn
from fastapi import FastAPI, WebSocket, WebSocketDisconnect

from castle.connection_manager import ConnectionManager
from castle.config import settings
from castle.handlers import process_message

# Configure structured logging
structlog.configure(
    processors=[
        structlog.stdlib.filter_by_level,
        structlog.stdlib.add_logger_name,
        structlog.stdlib.add_log_level,
        structlog.processors.TimeStamper(fmt="iso"),
        structlog.processors.JSONRenderer(),
    ],
    wrapper_class=structlog.stdlib.BoundLogger,
    context_class=dict,
    logger_factory=structlog.stdlib.LoggerFactory(),
)

logger = structlog.get_logger(__name__)

# Global connection manager
manager = ConnectionManager()


@asynccontextmanager
async def lifespan(app: FastAPI) -> AsyncGenerator[None, None]:
    """Application lifespan handler for startup/shutdown."""
    logger.info("castle_starting", version="0.1.0", host=settings.host, port=settings.port)
    yield
    logger.info("castle_shutting_down")
    await manager.disconnect_all()


app = FastAPI(
    title="Castle Server",
    description="Distributed command execution server for Hive agents",
    version="0.1.0",
    lifespan=lifespan,
)


@app.get("/health")
async def health_check() -> dict:
    """Health check endpoint."""
    return {
        "status": "healthy",
        "agents_connected": len(manager.connections),
    }


@app.get("/agents")
async def list_agents() -> dict:
    """List all connected agents."""
    return {
        "agents": [
            {
                "agent_id": conn.agent_id,
                "connected_at": conn.connected_at.isoformat(),
                "status": conn.status,
                "metadata": conn.metadata,
            }
            for conn in manager.connections.values()
        ]
    }


@app.websocket("/ws/agent")
async def agent_endpoint(websocket: WebSocket) -> None:
    """WebSocket endpoint for Hive agent connections."""
    await websocket.accept()
    agent_id: str | None = None

    try:
        # First message must be authentication
        auth_data = await asyncio.wait_for(websocket.receive_json(), timeout=10.0)

        if auth_data.get("type") != "register":
            logger.warning("invalid_auth_message", received_type=auth_data.get("type"))
            await websocket.close(code=1008, reason="Expected registration message")
            return

        agent_id = auth_data.get("agent_id")
        if not agent_id:
            await websocket.close(code=1008, reason="Missing agent_id")
            return

        metadata = {
            "hostname": auth_data.get("hostname"),
            "os": auth_data.get("os"),
            "arch": auth_data.get("arch"),
            "grains": auth_data.get("grains", {}),
        }

        await manager.connect(websocket, agent_id, metadata)
        logger.info("agent_connected", agent_id=agent_id, metadata=metadata)

        # Send acknowledgment
        await websocket.send_json({
            "type": "registered",
            "agent_id": agent_id,
            "server_time": asyncio.get_event_loop().time(),
        })

        # Main message loop
        while True:
            data = await websocket.receive_json()
            await process_message(manager, agent_id, data)

    except asyncio.TimeoutError:
        logger.warning("auth_timeout", agent_id=agent_id)
        await websocket.close(code=1008, reason="Authentication timeout")
    except WebSocketDisconnect:
        logger.info("agent_disconnected", agent_id=agent_id)
    except Exception as e:
        logger.exception("agent_error", agent_id=agent_id, error=str(e))
    finally:
        if agent_id:
            await manager.disconnect(agent_id)


def main() -> None:
    """Main entry point."""
    uvicorn.run(
        "castle.main:app",
        host=settings.host,
        port=settings.port,
        reload=settings.debug,
        log_level="info" if not settings.debug else "debug",
    )


if __name__ == "__main__":
    main()

