from pathlib import Path
from typing import Literal
from urllib.parse import urlsplit
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, field_validator


class CommandSpec(BaseModel):
    program: str
    args: list[str] = Field(default_factory=list)


class SidecarConfig(BaseModel):
    model_config = ConfigDict(extra="forbid")

    run_id: UUID
    name: str
    role: Literal["coordinator", "worker", "verifier"]
    model: str
    provider: Literal["mistral", "ollama", "llama_cpp"] = "mistral"
    base_url: str | None = None
    instructions: str
    initial_prompt: str
    workspace: Path
    ownership: list[str] = Field(default_factory=list)
    allowed_commands: list[CommandSpec] = Field(default_factory=list)
    approval_mode: Literal["auto", "ask"]
    read_only: bool
    database_path: Path
    max_command_seconds: int = 120
    branch: str | None = None

    @field_validator("base_url")
    @classmethod
    def validate_base_url(cls, value: str | None) -> str | None:
        if value is None:
            return None
        parsed = urlsplit(value)
        if (
            parsed.scheme not in {"http", "https"}
            or parsed.hostname is None
            or parsed.username is not None
            or parsed.password is not None
            or parsed.query
            or parsed.fragment
        ):
            raise ValueError("base URL must be an HTTP(S) URL without embedded credentials")
        return value.rstrip("/")
