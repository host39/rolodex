"""Verify the installed CLI against the built API and disposable PostgreSQL."""

import asyncio
import json
import os
import socket
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import uuid4

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from test_api import HOST, TOKEN, database, server


def exercise(environment):
    def command(*args, data=None, success=True):
        result = subprocess.run(
            ["rolodex", *map(str, args)],
            env=environment,
            input=json.dumps(data) if data is not None else None,
            text=True,
            capture_output=True,
            check=False,
            timeout=30,
        )
        assert (result.returncode == 0) == success, result.stderr
        return json.loads(result.stdout) if result.stdout else None

    command("init")
    coworker = command("create", data={"name": "Sample colleague"})
    unique = f"Library reading room {uuid4()}"
    data = {
        "name": "Sample contact",
        "met": unique,
        "relationships": [{"type": "colleague", "id": coworker["id"]}],
        "notes": "A synthetic record",
    }
    contact = command("create", data=data)
    identifier, revision = contact["id"], contact["revision"]
    assert command("search", "reading room") == [contact]
    assert command("links", identifier)[0]["name"] == coworker["name"]
    archived = command("archive", identifier, revision)
    assert command("search", "reading room") == []
    assert command("search", "reading room", "--archived") == [archived]
    command("restore", identifier, revision, success=False)
    command("restore", identifier, archived["revision"])
    restored = command("show", identifier)
    assert restored["data"] == data | {"archived": False}
    asyncio.run(
        verify_mcp(
            environment, identifier, coworker["id"], restored["revision"], unique
        )
    )
    assert command("show", identifier) == restored
    return unique


async def verify_mcp(environment, identifier, excluded, revision, met):
    config = StdioServerParameters(
        command="rolodex-mcp",
        env=environment
        | {"ROLODEX_MCP_IDS": identifier, "ROLODEX_MCP_FIELDS": "name,met"},
    )
    async with (
        stdio_client(config) as (reader, writer),
        ClientSession(reader, writer) as session,
    ):
        await session.initialize()
        lookup = await session.call_tool("lookup", {"id": identifier})
        assert lookup.structuredContent["fields"] == {
            "name": "Sample contact",
            "met": met,
        }
        blocked = await session.call_tool("lookup", {"id": excluded})
        assert blocked.isError
        proposal = await session.call_tool(
            "propose",
            {
                "id": identifier,
                "revision": revision,
                "changes": {"met": "New place"},
            },
        )
        assert proposal.structuredContent["status"] == "unverified_proposal"


def main():
    with socket.socket() as listener:
        listener.bind((HOST, 0))
        port = listener.getsockname()[1]
    with database() as (container, url), TemporaryDirectory() as directory:
        environment = dict(
            os.environ,
            DATABASE_URL=url,
            ROLODEX_TOKEN=TOKEN,
            BIND=f"{HOST}:{port}",
            ROLODEX_URL=f"http://{HOST}:{port}",
            ROLODEX_KEY_FILE=str(Path(directory) / "key"),
            AUTO_MIGRATE="true",
        )
        with server(environment):
            marker = exercise(environment)
        stored = subprocess.check_output(
            [
                "docker",
                "exec",
                container,
                "psql",
                "-U",
                "postgres",
                "-Atc",
                "SELECT convert_from(substring(ciphertext,1,4),'UTF8') || encode(ciphertext,'hex') FROM records",
            ],
            text=True,
        )
        assert len(stored.splitlines()) == 3 and marker.encode().hex() not in stored
        assert all(row.startswith("RDX1") for row in stored.splitlines())


if __name__ == "__main__":
    main()
