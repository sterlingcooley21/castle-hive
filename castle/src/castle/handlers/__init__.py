"""
Message Handlers - Process incoming messages from agents.
"""

from typing import Any

import structlog

from castle.connection_manager import ConnectionManager
from castle.schemas import MessageType

logger = structlog.get_logger(__name__)


async def process_message(
    manager: ConnectionManager, agent_id: str, data: dict[str, Any]
) -> None:
    """
    Process an incoming message from an agent.

    Routes messages to appropriate handlers based on message type.
    """
    msg_type = data.get("type")

    if not msg_type:
        logger.warning("message_missing_type", agent_id=agent_id, data=data)
        return

    try:
        match msg_type:
            case MessageType.HEARTBEAT | "heartbeat":
                await handle_heartbeat(manager, agent_id, data)
            case MessageType.RESPONSE | "response":
                await handle_response(manager, agent_id, data)
            case MessageType.PONG | "pong":
                await handle_pong(manager, agent_id, data)
            case _:
                logger.warning(
                    "unknown_message_type",
                    agent_id=agent_id,
                    msg_type=msg_type,
                )
    except Exception as e:
        logger.exception(
            "handler_error",
            agent_id=agent_id,
            msg_type=msg_type,
            error=str(e),
        )


async def handle_heartbeat(
    manager: ConnectionManager, agent_id: str, data: dict[str, Any]
) -> None:
    """Handle heartbeat message from agent."""
    manager.update_heartbeat(agent_id)

    # Update agent status if provided
    if agent := manager.get_agent(agent_id):
        if status := data.get("status"):
            agent.status = status
        if metrics := data.get("metrics"):
            agent.metadata["metrics"] = metrics

    logger.debug("heartbeat_received", agent_id=agent_id)


async def handle_response(
    manager: ConnectionManager, agent_id: str, data: dict[str, Any]
) -> None:
    """Handle command response from agent."""
    request_id = data.get("request_id")
    status = data.get("status")

    logger.info(
        "response_received",
        agent_id=agent_id,
        request_id=request_id,
        status=status,
    )

    # TODO: Route response to waiting request handlers
    # This would involve a pending requests map with Future objects


async def handle_pong(
    manager: ConnectionManager, agent_id: str, data: dict[str, Any]
) -> None:
    """Handle pong response (keepalive acknowledgment)."""
    manager.update_heartbeat(agent_id)
    logger.debug("pong_received", agent_id=agent_id)

