from pathlib import Path
from typing import Literal
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field


class CommandSpec(BaseModel):
    program: str
    args: list[str] = Field(default_factory=list)


class SidecarConfig(BaseModel):
    model_config = ConfigDict(extra="forbid")

    run_id: UUID
    name: str
    role: Literal["coordinator", "worker", "verifier"]
    model: str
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
