"""The trusted client inside the Android app. Called from `Engine.kt`.

The web service runs as long as the app. It holds the vault key only while Rolodex is unlocked.
"""

import json
import secrets
import threading
from base64 import b64decode
from pathlib import Path

import rolodex_web
from rolodex import Client, RolodexError
from rolodex.web import WebServer

# Fixed, because the page keeps its preferences by origin.
PORT = 8765


class PhoneServer(WebServer):
    def lock(self):
        super().lock()
        self.client = None


server: PhoneServer | None = None


def start() -> str:
    """The page's origin, or nothing when another app holds the port."""
    global server
    if server is None:
        try:
            server = PhoneServer(PORT, None, Path(rolodex_web.__file__).parent)
        except OSError:
            return ""
        threading.Thread(target=server.serve_forever, daemon=True).start()
    return server.origin


def unlock(vault: str, summaries: str, first: bool) -> str:
    """Answer with a code that opens one browser session, or with an error."""
    values = json.loads(vault)
    try:
        client = Client(
            values["url"],
            values["token"],
            b64decode(values["key"]),
            Path(summaries),
        )
        if first:
            client.check_key()
    except RolodexError as error:
        return json.dumps({"error": str(error)})
    server.client = client
    server.code = secrets.token_urlsafe(24)
    return json.dumps({"code": server.code})


def lock():
    server.lock()
