"""
Message Schemas - Pydantic Models for Protocol Messages

Type-safe message definitions for Castle/Hive communication.
"""

import uuid
from datetime import datetime
from enum import Enum
from typing import Any, Literal, Optional

from pydantic import BaseModel, Field


class MessageType(str, Enum):
    """Message type discriminator."""

    REGISTER = "register"
    REGISTERED = "registered"
    COMMAND = "command"
    RESPONSE = "response"
    HEARTBEAT = "heartbeat"
    PING = "ping"
    PONG = "pong"
    ERROR = "error"


class BaseMessage(BaseModel):
    """Base message with common fields."""

    message_id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    timestamp: datetime = Field(default_factory=datetime.utcnow)


class RegisterMessage(BaseMessage):
    """Agent registration message."""

    type: Literal[MessageType.REGISTER] = MessageType.REGISTER
    agent_id: str
    hostname: str
    os: str
    arch: str
    version: str = "0.1.0"
    grains: dict[str, str] = Field(default_factory=dict)


class RegisteredMessage(BaseMessage):
    """Server acknowledgment of registration."""

    type: Literal[MessageType.REGISTERED] = MessageType.REGISTERED
    agent_id: str
    server_time: float


class CommandMessage(BaseMessage):
    """Command from server to agent."""

    type: Literal[MessageType.COMMAND] = MessageType.COMMAND
    command: str
    args: list[str] = Field(default_factory=list)
    params: dict[str, Any] = Field(default_factory=dict)
    timeout_seconds: int = 30
    env: dict[str, str] = Field(default_factory=dict)
    working_dir: Optional[str] = None


class ResponseMessage(BaseMessage):
    """Response from agent to server."""

    type: Literal[MessageType.RESPONSE] = MessageType.RESPONSE
    request_id: str  # Original message_id
    status: Literal["success", "error", "pending", "timeout"]
    exit_code: Optional[int] = None
    stdout: Optional[str] = None
    stderr: Optional[str] = None
    data: Optional[dict[str, Any]] = None
    error: Optional[str] = None
    duration_ms: Optional[int] = None


class HeartbeatMessage(BaseMessage):
    """Periodic heartbeat message."""

    type: Literal[MessageType.HEARTBEAT] = MessageType.HEARTBEAT
    status: str = "healthy"
    metrics: dict[str, Any] = Field(default_factory=dict)


class PingMessage(BaseMessage):
    """Ping message for keepalive."""

    type: Literal[MessageType.PING] = MessageType.PING


class PongMessage(BaseMessage):
    """Pong response to ping."""

    type: Literal[MessageType.PONG] = MessageType.PONG


class ErrorMessage(BaseMessage):
    """Error message."""

    type: Literal[MessageType.ERROR] = MessageType.ERROR
    error_code: str
    error_message: str
    details: Optional[dict[str, Any]] = None

