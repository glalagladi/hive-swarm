from pydantic import BaseModel, Field

from .config import CommandSpec


class WorkerPlan(BaseModel):
    name: str
    role: str
    objective: str
    ownership: list[str]
    done_criteria: str
    allowed_commands: list[CommandSpec] = Field(default_factory=list)


class CoordinatorPlan(BaseModel):
    task: str
    workers: list[WorkerPlan]
    verification_commands: list[CommandSpec]


class VerificationReport(BaseModel):
    passed: bool
    summary: str = Field(max_length=500)
    failures: list[str] = Field(default_factory=list, max_length=10)
