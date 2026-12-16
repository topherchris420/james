"""Exercise the James GUI against Freefall's Python MCP server, offline.

Use a Freefall environment as described in docs/FREEFALL.md. Only an
in-memory task store and synthetic JPEG are exposed. Never connect to a
running app, start a capture backend or forward a command.
"""

import asyncio
import io
import os
from pathlib import Path
import secrets
import socket
from types import SimpleNamespace
from unittest.mock import Mock

import uvicorn
from PIL import Image

from freefall.config import Config
from freefall.mcp import build
from freefall.server.session import Session
from freefall.types import Frame


class Fixture:
    def __init__(self):
        self.calls = []
        self.session = session = Session(Config(decider="fake"))
        session.capture = SimpleNamespace(stop=Mock())
        first = session.tasks.add("Check the tempo")
        session.user_tasks.add(first.id)
        session.tasks.note("Rate was constant.", first.id)
        session.tasks.add("Private second task")

    async def call(self, op, **kwargs):
        if op not in ("tasks", "observe") or kwargs or not self.session.capture:
            raise ValueError("Only synthetic observations are supported")
        if op == "observe":
            # Every poll has a newer sequence. The first live image changes
            # once, then the same pixels keep arriving with new sequence IDs.
            jpeg = io.BytesIO()
            red = 210 if self.calls.count("observe") >= 4 else 30
            Image.new("RGB", (80, 36), (red, 80, 140)).save(jpeg, format="JPEG")
            self.session.ring.push(Frame(jpeg.getvalue(), 80, 36, self.session.clock.now()))
        self.calls.append(op)
        return await self.session.call(op)


async def main():
    fixture = Fixture()
    key = secrets.token_hex(32)
    os.environ["FREEFALL_MCP_TOKEN"] = key
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        host, port = sock.getsockname()
        app = build(fixture, host, port, http=True).streamable_http_app()
        del os.environ["FREEFALL_MCP_TOKEN"]
        server = uvicorn.Server(uvicorn.Config(app, log_level="error"))
        running = asyncio.create_task(server.serve(sockets=[sock]))
        try:
            async with asyncio.timeout(10):
                while not server.started:
                    if running.done():
                        raise RuntimeError("Fixture server failed to start")
                    await asyncio.sleep(0.01)
            child = await asyncio.create_subprocess_exec(
                "cargo", "test", "--locked", "-p", "james-desktop",
                "freefall_upstream_synthetic_session", "--", "--ignored",
                env=dict(os.environ, JAMES_FIXTURE_PORT=str(port), JAMES_FIXTURE_KEY=key),
                cwd=Path(__file__).resolve().parents[1],
            )
            status = await child.wait()
            if (status or len(fixture.calls) < 7 or fixture.calls[0] != "tasks"
                    or set(fixture.calls[1:]) != {"observe"}):
                raise RuntimeError(f"Freefall test failed: {status}, {fixture.calls}")
        finally:
            server.should_exit = True
            await running
            await fixture.session.close()


if __name__ == "__main__":
    asyncio.run(main())
