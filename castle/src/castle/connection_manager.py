"""
Connection Manager - Agent Connection Tracking

MeshCentral-inspired connection manager with heartbeat monitoring.
"""

import asyncio
from dataclasses import dataclass, field
from datetime import datetime
from typing import Dict, Optional

import structlog
from fastapi import WebSocket

logger = structlog.get_logger(__name__)


@dataclass
class AgentConnection:
    """Represents a connected Hive agent."""

    agent_id: str
    websocket: WebSocket
    connected_at: datetime = field(default_factory=datetime.utcnow)
    metadata: Dict = field(default_factory=dict)
    status: str = "connected"
    last_heartbeat: datetime = field(default_factory=datetime.utcnow)


class ConnectionManager:
    """
    Manages WebSocket connections from Hive agents.

    Features:
    - Concurrent connection tracking with asyncio locks
    - Automatic heartbeat monitoring
    - Graceful reconnection handling
    - Command dispatch with timeout support
    """

    def __init__(self, heartbeat_interval: float = 30.0, heartbeat_timeout: float = 90.0):
        self.connections: Dict[str, AgentConnection] = {}
        self.lock = asyncio.Lock()
        self.heartbeat_tasks: Dict[str, asyncio.Task] = {}
        self.heartbeat_interval = heartbeat_interval
        self.heartbeat_timeout = heartbeat_timeout
        self._pending_responses: Dict[str, asyncio.Future] = {}

    async def connect(
        self, ws: WebSocket, agent_id: str, metadata: Optional[dict] = None
    ) -> None:
        """Register a new agent connection."""
        async with self.lock:
            # Handle reconnection - close existing connection
            if agent_id in self.connections:
                logger.info("agent_reconnecting", agent_id=agent_id)
                try:
                    await self.connections[agent_id].websocket.close()
                except Exception:
                    pass
                # Cancel existing heartbeat task
                if agent_id in self.heartbeat_tasks:
                    self.heartbeat_tasks[agent_id].cancel()

            self.connections[agent_id] = AgentConnection(
                agent_id=agent_id,
                websocket=ws,
                metadata=metadata or {},
            )

            # Start heartbeat monitoring
            self.heartbeat_tasks[agent_id] = asyncio.create_task(
                self._heartbeat_monitor(agent_id)
            )

    async def disconnect(self, agent_id: str) -> None:
        """Remove an agent connection."""
        async with self.lock:
            if agent_id in self.heartbeat_tasks:
                self.heartbeat_tasks[agent_id].cancel()
                del self.heartbeat_tasks[agent_id]

            if agent_id in self.connections:
                try:
                    await self.connections[agent_id].websocket.close()
                except Exception:
                    pass
                del self.connections[agent_id]
                logger.info("agent_removed", agent_id=agent_id)

    async def disconnect_all(self) -> None:
        """Disconnect all agents gracefully."""
        agent_ids = list(self.connections.keys())
        for agent_id in agent_ids:
            await self.disconnect(agent_id)

    async def send_command(
        self, agent_id: str, command: dict, timeout: float = 30.0
    ) -> bool:
        """Send a command to an agent."""
        if agent_id not in self.connections:
            logger.warning("send_to_unknown_agent", agent_id=agent_id)
            return False

        try:
            await asyncio.wait_for(
                self.connections[agent_id].websocket.send_json(command),
                timeout=timeout,
            )
            return True
        except asyncio.TimeoutError:
            logger.warning("send_timeout", agent_id=agent_id)
            await self.disconnect(agent_id)
            return False
        except Exception as e:
            logger.exception("send_error", agent_id=agent_id, error=str(e))
            await self.disconnect(agent_id)
            return False

    async def broadcast(self, message: dict, exclude: Optional[list] = None) -> int:
        """Broadcast a message to all connected agents."""
        exclude = exclude or []
        sent_count = 0

        for agent_id in list(self.connections.keys()):
            if agent_id not in exclude:
                if await self.send_command(agent_id, message):
                    sent_count += 1

        return sent_count

    def update_heartbeat(self, agent_id: str) -> None:
        """Update the last heartbeat time for an agent."""
        if agent_id in self.connections:
            self.connections[agent_id].last_heartbeat = datetime.utcnow()

    async def _heartbeat_monitor(self, agent_id: str) -> None:
        """Monitor agent heartbeat and disconnect on timeout."""
        while True:
            await asyncio.sleep(self.heartbeat_interval)

            if agent_id not in self.connections:
                return

            conn = self.connections[agent_id]
            elapsed = (datetime.utcnow() - conn.last_heartbeat).total_seconds()

            if elapsed > self.heartbeat_timeout:
                logger.warning(
                    "heartbeat_timeout",
                    agent_id=agent_id,
                    elapsed_seconds=elapsed,
                )
                await self.disconnect(agent_id)
                return

            # Send ping to keep connection alive
            try:
                await conn.websocket.send_json({"type": "ping"})
            except Exception:
                await self.disconnect(agent_id)
                return

    def get_agent(self, agent_id: str) -> Optional[AgentConnection]:
        """Get agent connection by ID."""
        return self.connections.get(agent_id)

    def get_agents_by_grain(self, grain_key: str, grain_value: str) -> list:
        """Find agents matching a specific grain value (SaltStack pattern)."""
        matching = []
        for conn in self.connections.values():
            grains = conn.metadata.get("grains", {})
            if grains.get(grain_key) == grain_value:
                matching.append(conn)
        return matching

