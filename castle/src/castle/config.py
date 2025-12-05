"""
Castle Server Configuration

Environment-based configuration using Pydantic Settings.
"""

from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    """Server configuration loaded from environment variables."""

    model_config = SettingsConfigDict(
        env_prefix="CASTLE_",
        env_file=".env",
        env_file_encoding="utf-8",
    )

    # Server settings
    host: str = "0.0.0.0"
    port: int = 8000
    debug: bool = False

    # Authentication
    secret_key: str = "change-me-in-production"
    jwt_algorithm: str = "HS256"
    token_expire_minutes: int = 60

    # WebSocket settings
    heartbeat_interval: float = 30.0
    heartbeat_timeout: float = 90.0
    command_timeout: float = 30.0

    # TLS settings (optional)
    tls_cert_file: str | None = None
    tls_key_file: str | None = None


settings = Settings()

