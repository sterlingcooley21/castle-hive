"""Tests for the ConnectionManager."""

import pytest
from unittest.mock import AsyncMock, MagicMock
from datetime import datetime

from castle.connection_manager import ConnectionManager, AgentConnection


@pytest.fixture
def manager():
    """Create a fresh ConnectionManager for each test."""
    return ConnectionManager(heartbeat_interval=1.0, heartbeat_timeout=3.0)


@pytest.fixture
def mock_websocket():
    """Create a mock WebSocket."""
    ws = AsyncMock()
    ws.send_json = AsyncMock()
    ws.close = AsyncMock()
    return ws


class TestConnectionManager:
    """Tests for ConnectionManager."""

    @pytest.mark.asyncio
    async def test_connect_new_agent(self, manager, mock_websocket):
        """Test connecting a new agent."""
        await manager.connect(mock_websocket, "agent-1", {"hostname": "test-host"})

        assert "agent-1" in manager.connections
        assert manager.connections["agent-1"].agent_id == "agent-1"
        assert manager.connections["agent-1"].metadata["hostname"] == "test-host"

    @pytest.mark.asyncio
    async def test_connect_reconnecting_agent(self, manager, mock_websocket):
        """Test reconnecting an existing agent."""
        old_ws = AsyncMock()
        await manager.connect(old_ws, "agent-1")

        await manager.connect(mock_websocket, "agent-1")

        assert "agent-1" in manager.connections
        assert manager.connections["agent-1"].websocket == mock_websocket
        old_ws.close.assert_called_once()

    @pytest.mark.asyncio
    async def test_disconnect_agent(self, manager, mock_websocket):
        """Test disconnecting an agent."""
        await manager.connect(mock_websocket, "agent-1")
        await manager.disconnect("agent-1")

        assert "agent-1" not in manager.connections
        mock_websocket.close.assert_called_once()

    @pytest.mark.asyncio
    async def test_send_command_success(self, manager, mock_websocket):
        """Test sending a command to an agent."""
        await manager.connect(mock_websocket, "agent-1")

        result = await manager.send_command("agent-1", {"type": "command", "cmd": "ls"})

        assert result is True
        mock_websocket.send_json.assert_called_once()

    @pytest.mark.asyncio
    async def test_send_command_unknown_agent(self, manager):
        """Test sending a command to an unknown agent."""
        result = await manager.send_command("unknown", {"type": "command"})
        assert result is False

    def test_get_agents_by_grain(self, manager):
        """Test filtering agents by grain."""
        # Create connections directly for testing
        manager.connections["agent-1"] = AgentConnection(
            agent_id="agent-1",
            websocket=MagicMock(),
            metadata={"grains": {"os": "linux", "arch": "x86_64"}},
        )
        manager.connections["agent-2"] = AgentConnection(
            agent_id="agent-2",
            websocket=MagicMock(),
            metadata={"grains": {"os": "windows", "arch": "x86_64"}},
        )
        manager.connections["agent-3"] = AgentConnection(
            agent_id="agent-3",
            websocket=MagicMock(),
            metadata={"grains": {"os": "linux", "arch": "arm64"}},
        )

        linux_agents = manager.get_agents_by_grain("os", "linux")

        assert len(linux_agents) == 2
        agent_ids = [a.agent_id for a in linux_agents]
        assert "agent-1" in agent_ids
        assert "agent-3" in agent_ids

    def test_update_heartbeat(self, manager):
        """Test updating agent heartbeat."""
        manager.connections["agent-1"] = AgentConnection(
            agent_id="agent-1",
            websocket=MagicMock(),
            last_heartbeat=datetime(2024, 1, 1),
        )

        manager.update_heartbeat("agent-1")

        assert manager.connections["agent-1"].last_heartbeat > datetime(2024, 1, 1)

