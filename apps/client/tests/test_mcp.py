import asyncio
import io
import json
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from importlib.util import find_spec
from pathlib import Path
from unittest.mock import patch
from uuid import uuid4

from rolodex import Client, Record, RolodexError
from rolodex.client import initialize
from rolodex.proposals import Access, confirm, main
from test_client import Service, contact

if find_spec("mcp"):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
else:
    ClientSession = None


class AccessTests(unittest.TestCase):
    def test_no_default_access(self):
        with patch.dict(os.environ, {}, clear=True), self.assertRaises(RolodexError):
            Access.configured()
        for fields in ("", "*", "name,notes", "photos", "phone_sync", "relationships"):
            with self.subTest(fields=fields), self.assertRaises(RolodexError):
                Access(str(uuid4()), fields)
        for identifiers in ("", "*", "../", "one,two"):
            with self.assertRaises(RolodexError):
                Access(identifiers, "name")

    def test_terminal_review(self):
        record = Record(
            str(uuid4()), 1, {"name": "Pat", "work": "Teacher", "notes": "Private"}
        )
        for response in ("", "Y", "apply", "APPLY"):
            with self.subTest(response=response), patch("builtins.open") as terminal:
                terminal.return_value.__enter__.return_value.readline.return_value = (
                    response + "\n"
                )
                self.assertEqual(
                    confirm(record, {"work": "Artist"}), response == "APPLY"
                )
                shown = str(
                    terminal.return_value.__enter__.return_value.write.call_args_list
                )
                for word in ("Artist", "Teacher", "Pat", record.id):
                    self.assertIn(word, shown)
                self.assertNotIn("Private", shown)

    def test_search_projection(self):
        identifier = str(uuid4())
        record = Record(identifier, 1, {"name": "Pat", "work": "Teacher"})
        with patch.object(Client, "get", return_value=record):
            access = Access(identifier, "work")
            client = Client("http://127.0.0.1", uuid4().hex, os.urandom(32))
            self.assertEqual(access.search(client, "Pat"), {"matches": []})
            self.assertEqual(
                access.search(client, "Teacher"),
                {"matches": [{"id": identifier, "revision": 1}]},
            )


@unittest.skipUnless(ClientSession, "Install .[mcp] to exercise the stdio SDK")
class ProtocolTests(Service):
    def test_local_session(self):
        with tempfile.TemporaryDirectory() as directory:
            env = {
                "ROLODEX_KEY_FILE": str(Path(directory) / "key"),
                "ROLODEX_TOKEN": self.server.token,
                "ROLODEX_URL": self.url,
            }
            with patch.dict(os.environ, env):
                initialize()
                self.client = Client.configured()
                self.allowed = self.client.create(contact())
                self.excluded = self.client.create({"name": "Sensitive"})
                self.archived = self.client.create(
                    {"name": "Archived", "archived": True}
                )
                env.update(
                    {
                        "ROLODEX_MCP_IDS": f"{self.allowed.id},{self.archived.id}",
                        "ROLODEX_MCP_FIELDS": "name,met,work,tags",
                    }
                )
                with patch.dict(os.environ, env):
                    proposal = asyncio.run(self.session(env))
                    self.assertEqual(self.client.get(self.allowed.id), self.allowed)
                    self.assertEqual(proposal["status"], "unverified_proposal")
                    self.assertEqual(self.review(proposal, False), 1)
                    self.assertEqual(self.client.get(self.allowed.id), self.allowed)
                    self.assertEqual(
                        self.review(
                            {**proposal, "changes": {"phone_sync": False}}, True
                        ),
                        1,
                    )
                    self.assertEqual(self.review(proposal, True), 0)
                    updated = self.client.get(self.allowed.id)
                    self.assertEqual(updated.data, contact() | {"work": "Illustrator"})
                    self.assertEqual(self.review(proposal, True), 1)
                    self.assertEqual(self.client.get(self.allowed.id), updated)

    def review(self, proposal, accept):
        with (
            patch("rolodex.proposals.confirm", return_value=accept),
            patch(
                "sys.stdin", io.TextIOWrapper(io.BytesIO(json.dumps(proposal).encode()))
            ),
            redirect_stderr(io.StringIO()),
            redirect_stdout(io.StringIO()),
        ):
            return main()

    async def session(self, env):
        params = StdioServerParameters(
            command=sys.executable, args=["-m", "rolodex.mcp_server"], env=env
        )
        async with (
            asyncio.timeout(30),
            stdio_client(params) as (reader, writer),
            ClientSession(reader, writer) as sdk,
        ):
            await sdk.initialize()
            self.assertEqual(
                {tool.name for tool in (await sdk.list_tools()).tools},
                {"search", "lookup", "propose"},
            )
            result = await sdk.call_tool("lookup", {"id": self.allowed.id})
            self.assertFalse(result.isError)
            self.assertEqual(
                result.structuredContent["fields"],
                {
                    key: self.allowed.data[key]
                    for key in ("name", "met", "work", "tags")
                },
            )
            self.assertNotIn("Private", str(result))
            for query in ("Puzzle", "Private", "Archived", "Sensitive", "Station", ""):
                found = await sdk.call_tool("search", {"query": query})
                self.assertFalse(found.isError)
                self.assertEqual(
                    len(found.structuredContent["matches"]),
                    int(query in ("Station", "")),
                )
            update = {
                "id": self.allowed.id,
                "revision": 1,
                "changes": {"work": "Illustrator"},
            }
            for name, arguments in [
                ("lookup", {"id": self.excluded.id}),
                ("lookup", {"id": self.archived.id}),
                ("lookup", {"id": self.allowed.id, "fields": ["notes"]}),
                ("propose", {**update, "id": self.excluded.id}),
                ("propose", {**update, "revision": 2}),
                ("propose", {**update, "changes": {"notes": "No"}}),
                ("propose", {**update, "changes": {"tags": [1]}}),
                ("apply", update),
            ]:
                denied = await sdk.call_tool(name, arguments)
                self.assertTrue(denied.isError, (name, arguments))
                self.assertNotIn("Sensitive", str(denied))
            response = await sdk.call_tool("propose", update)
            self.assertFalse(response.isError)
            return response.structuredContent
