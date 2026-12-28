import asyncio
import sys

from .config import SidecarConfig
from .runtime import SidecarRuntime


def main() -> None:
    raw = sys.stdin.buffer.readline()
    if not raw:
        return
    config = SidecarConfig.model_validate_json(raw)
    asyncio.run(SidecarRuntime(config).run())


if __name__ == "__main__":
    main()
