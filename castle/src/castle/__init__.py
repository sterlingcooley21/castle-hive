"""
Castle - Distributed Command Execution Server

A Python FastAPI WebSocket server for coordinating Hive agents.
Implements patterns from MeshCentral, Sliver, SaltStack, and Teleport.
"""

__version__ = "0.1.0"
__author__ = "Sterling"

from castle.connection_manager import ConnectionManager, AgentConnection
from castle.schemas import (
    MessageType,
    CommandMessage,
    ResponseMessage,
    HeartbeatMessage,
    RegisterMessage,
)

__all__ = [
    "ConnectionManager",
    "AgentConnection",
    "MessageType",
    "CommandMessage",
    "ResponseMessage",
    "HeartbeatMessage",
    "RegisterMessage",
]

