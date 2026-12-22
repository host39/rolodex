"""Serve a browser client on the trusted machine that holds the vault key."""

import argparse
import json
import mimetypes
import secrets
import threading
import time
from datetime import date
from hmac import compare_digest
from http.cookies import CookieError, SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from itertools import islice
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from .client import Client, Conflict, NotFound
from .filters import facets, upcoming_dates
from .model import MAX_JSON, RolodexError, parse_object, require
from .proposals import MAX_PROPOSAL, Access
from .relations import PAIRS, connect
from .review import duplicates, merge, merge_plan
from .transfer import apply_import, export_json, preview_import, select

COOKIE = "rolodex_session"
SESSION_AGE = 8 * 60 * 60
MAX_LISTED = 5000
SUMMARY_FIELDS = {
    "name",
    "work",
    "employer",
    "met",
    "numbers",
    "tags",
    "dates",
    "relationships",
    "phone_sync",
    "archived",
    "archived_on",
    "custom",
    "starred",
}


def export_record(record):
    return {"id": record.id, "revision": record.revision, "data": record.data}


def project(record):
    return {
        **export_record(record),
        "data": {
            key: value for key, value in record.data.items() if key in SUMMARY_FIELDS
        },
        "hasPhoto": bool(record.data.get("photos")),
    }


def listed(records):
    found = list(islice(records, MAX_LISTED + 1))
    require(len(found) <= MAX_LISTED, f"Narrow the search to {MAX_LISTED:,} contacts")
    return sorted(found, key=lambda item: (item.data["name"].casefold(), item.id))


def coming_up(data, days):
    return [
        event
        | {
            "years": date.fromisoformat(event["date"]).year
            - date.fromisoformat(data["dates"][event["label"]]).year
        }
        for event in upcoming_dates(data, days=days)
    ]


class WebServer(ThreadingHTTPServer):
    request_queue_size = 16

    def __init__(self, port, client, directory):
        super().__init__(("127.0.0.1", port), Handler)
        self.client = client
        self.directory = directory.resolve()
        self.authority = f"127.0.0.1:{self.server_port}"
        self.origin = f"http://{self.authority}"
        self.code = secrets.token_urlsafe(24)
        self.session = ""
        self.expires = 0
        self.capacity = threading.BoundedSemaphore(12)
        self.session_lock = threading.Lock()

    def unlock(self, code):
        with self.session_lock:
            if not isinstance(code, str) or not compare_digest(
                code.encode("utf-8"), self.code.encode("ascii")
            ):
                return None
            self.session = secrets.token_urlsafe(32)
            self.expires = time.monotonic() + SESSION_AGE
            return self.session

    def unlocked(self, cookie):
        with self.session_lock:
            return (
                bool(self.session)
                and time.monotonic() < self.expires
                and compare_digest(cookie.encode("utf-8"), self.session.encode("ascii"))
            )

    def lock(self):
        with self.session_lock:
            self.session = ""
            self.expires = 0

    def get_request(self):
        connection, address = super().get_request()
        connection.settimeout(15)
        return connection, address

    def process_request(self, request, client_address):
        if not self.capacity.acquire(blocking=False):
            self.shutdown_request(request)
            return
        try:
            super().process_request(request, client_address)
        except BaseException:
            self.capacity.release()
            raise

    def process_request_thread(self, request, client_address):
        try:
            super().process_request_thread(request, client_address)
        finally:
            self.capacity.release()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        # Paths can contain contact IDs and search terms.
        return

    def do_GET(self):
        self.dispatch()

    def do_POST(self):
        self.dispatch()

    def do_PATCH(self):
        self.dispatch()

    def do_DELETE(self):
        self.dispatch()

    def send_bytes(self, status, data, media, **headers):
        self.send_response(status)
        self.send_header("Content-Type", media)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header(
            "Content-Security-Policy",
            "default-src 'self'; object-src 'none'; frame-ancestors 'none'; "
            "base-uri 'none'; form-action 'self'; img-src 'self' blob: data:; "
            "style-src 'self' 'unsafe-inline'",
        )
        for key, value in headers.items():
            self.send_header(key.replace("_", "-"), value)
        self.end_headers()
        self.wfile.write(data)

    def send_json(self, value, status=200, **headers):
        self.send_bytes(
            status,
            json.dumps(value, ensure_ascii=False).encode("utf-8"),
            "application/json; charset=utf-8",
            **headers,
        )

    def error(self, status, message):
        self.send_json({"error": message}, status)

    def read_json(self, limit=MAX_JSON):
        sizes = self.headers.get_all("Content-Length", [])
        require(
            not self.headers.get("Transfer-Encoding"), "Unsupported request framing"
        )
        require(
            len(sizes) == 1 and sizes[0].isascii() and sizes[0].isdigit(),
            "Expected Content-Length",
        )
        length = int(sizes[0])
        if length > limit:
            raise OverflowError
        require(self.headers.get_content_type() == "application/json", "Expected JSON")
        return parse_object(self.rfile.read(length))

    def is_unlocked(self):
        try:
            cookies = SimpleCookie(self.headers.get("Cookie", ""))
            return COOKIE in cookies and self.server.unlocked(cookies[COOKIE].value)
        except CookieError:
            return False

    def dispatch(self):
        try:
            if self.headers.get_all("Host") != [self.server.authority]:
                self.error(403, "Use the local address printed by Rolodex")
                return
            if self.command != "GET" and self.headers.get_all("Origin") != [
                self.server.origin
            ]:
                self.error(403, "Request must come from the local Rolodex page")
                return
            path = urlsplit(self.path)
            if path.scheme or path.netloc:
                self.error(400, "Invalid request")
                return
            if path.path == "/api/session":
                self.handle_session()
            elif path.path.startswith("/api/"):
                if self.is_unlocked():
                    self.handle_api(path.path, path.query)
                else:
                    self.error(401, "Unlock Rolodex first")
            elif self.command == "GET":
                self.serve_asset(path.path)
            else:
                self.error(405, "Method unavailable")
        except Conflict as error:
            self.error(412, str(error))
        except NotFound as error:
            self.error(404, str(error))
        except RolodexError as error:
            self.error(400, str(error))
        except OverflowError:
            self.error(413, "Request too large")
        except ValueError:
            self.error(400, "Invalid request")
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            return

    def handle_session(self):
        if self.command == "GET":
            self.send_json({"unlocked": self.is_unlocked()})
        elif self.command == "POST":
            body = self.read_json(2048)
            token = self.server.unlock(body.get("code"))
            if not token:
                self.error(401, "Incorrect local unlock code")
                return
            self.send_json(
                {"unlocked": True},
                Set_Cookie=f"{COOKIE}={token}; Path=/; Max-Age={SESSION_AGE}; HttpOnly; SameSite=Strict",
            )
        elif self.command == "DELETE" and self.is_unlocked():
            self.server.lock()
            self.send_json(
                {},
                Set_Cookie=f"{COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict",
            )
        else:
            self.error(405, "Method unavailable")

    def handle_api(self, path, query):
        if path.startswith("/api/contacts"):
            self.handle_contacts(path, query)
        elif path == "/api/overview" and self.command == "GET":
            records = listed(self.server.client.search())
            self.send_json(
                {
                    "records": [project(record) for record in records],
                    "links": connect(records),
                    "facets": facets(records),
                    "duplicates": duplicates(records),
                    "relationshipPairs": PAIRS,
                }
            )
        elif path == "/api/duplicates/merge" and self.command == "POST":
            self.handle_merge()
        elif path == "/api/duplicates/plan" and self.command == "POST":
            body = self.read_json(2048)
            require(body.keys() == {"primary", "secondary"}, "Choose two contacts")
            require(body["primary"] != body["secondary"], "Choose different contacts")
            primary = self.server.client.get(body["primary"])
            secondary = self.server.client.get(body["secondary"])
            require(
                not primary.data.get("archived") and not secondary.data.get("archived"),
                "Choose active contacts",
            )
            self.send_json(
                {
                    **merge_plan(primary, secondary),
                    "primaryRevision": primary.revision,
                    "secondaryRevision": secondary.revision,
                }
            )
        elif (
            path in {"/api/import/preview", "/api/import/apply"}
            and self.command == "POST"
        ):
            self.handle_import(path)
        elif (
            path in {"/api/proposals/preview", "/api/proposals/apply"}
            and self.command == "POST"
        ):
            self.handle_proposal(path)
        elif path == "/api/export" and self.command == "POST":
            body = self.read_json(2048)
            require(
                body.keys() <= {"confirmed", "archived"}
                or body.keys() == {"confirmed", "ids"},
                "Invalid export request",
            )
            archived = body.get("archived")
            require(
                archived is None or type(archived) is bool, "Invalid archive selection"
            )
            require(body.get("confirmed") is True, "Confirm the plaintext export first")
            client = self.server.client
            if "ids" in body:
                records = select(client, body["ids"])
            elif archived is None:
                records = client.records()
            else:
                records = (
                    record
                    for record in client.records()
                    if record.data.get("archived", False) == archived
                )
            exported = export_json(records, confirmed=True)
            self.send_bytes(
                200,
                exported.encode("utf-8"),
                "application/json; charset=utf-8",
                Content_Disposition='attachment; filename="rolodex-contacts.json"',
            )
        else:
            self.error(404, "Unknown route")

    def handle_merge(self):
        body = self.read_json(2048)
        require(
            body.keys()
            == {
                "primary",
                "secondary",
                "primaryRevision",
                "secondaryRevision",
                "confirmed",
            }
            and body["confirmed"] is True,
            "Review and confirm the merge first",
        )
        client = self.server.client
        primary = client.get(body["primary"])
        secondary = client.get(body["secondary"])
        if (primary.revision, secondary.revision) != (
            body["primaryRevision"],
            body["secondaryRevision"],
        ):
            raise Conflict()
        self.send_json(export_record(merge(client, primary, secondary, confirmed=True)))

    def handle_proposal(self, path):
        body = self.read_json(64 * 1024)
        preview = path == "/api/proposals/preview"
        require(
            (
                body.keys() == {"text"}
                if preview
                else (
                    body.keys() == {"text", "confirmed"} and body["confirmed"] is True
                )
            ),
            "Review and confirm the proposal before applying it",
        )
        require(isinstance(body["text"], str), "Provide proposal JSON")
        raw = body["text"].encode("utf-8")
        require(len(raw) <= MAX_PROPOSAL, "Proposal too large")
        proposal = parse_object(raw)
        client = self.server.client
        record = Access.configured().check(client, proposal)
        changes = proposal["changes"]
        if preview:
            self.send_json(
                {
                    "id": record.id,
                    "revision": record.revision,
                    "name": record.data["name"],
                    "current": {key: record.data.get(key) for key in changes},
                    "changes": changes,
                }
            )
        else:
            self.send_json(
                export_record(client.update(record.id, record.revision, changes))
            )

    def handle_import(self, path):
        body = self.read_json(32 * 1024 * 1024)
        if path == "/api/import/preview":
            require(body.keys() == {"text"}, "Provide contact import text")
            self.send_json(preview_import(body["text"]))
        else:
            require(
                body.keys() == {"text", "digest", "confirmed"}
                and body["confirmed"] is True,
                "Confirm the preview before importing",
            )
            identifiers = apply_import(
                self.server.client,
                body["text"],
                body["digest"],
                confirmed=True,
            )
            self.send_json({"ids": identifiers}, 201)

    def handle_contacts(self, path, query):
        client = self.server.client
        if path == "/api/contacts":
            if self.command == "GET":
                parameters = parse_qs(query, keep_blank_values=True, max_num_fields=200)
                self.send_json({"records": list_contacts(client, parameters)})
                return
            if self.command == "POST":
                body = self.read_json()
                require(body.keys() == {"data"}, "Expected contact data")
                self.send_json(export_record(client.create(body["data"])), 201)
                return

        segments = path.split("/")
        if segments[:3] != ["", "api", "contacts"] or len(segments) not in (4, 5):
            self.error(404, "Unknown route")
            return
        identifier = segments[3]
        if len(segments) == 4 and self.command == "GET":
            self.send_json(export_record(client.get(identifier)))
        elif len(segments) == 4 and self.command == "PATCH":
            body = self.read_json()
            require(
                body.keys() == {"revision", "changes"},
                "Expected a revision and changes",
            )
            saved = client.update(identifier, body["revision"], body["changes"])
            self.send_json(export_record(saved))
        elif len(segments) == 4 and self.command == "DELETE":
            body = self.read_json(2048)
            require(
                body.keys() == {"revision", "confirmed"} and body["confirmed"] is True,
                "Confirm the deletion first",
            )
            client.delete(identifier, body["revision"])
            self.send_json({})
        elif self.command == "GET" and segments[4:] == ["photo"]:
            photo = client.thumbnail(identifier)
            if photo:
                self.send_bytes(200, photo, "image/jpeg")
            else:
                self.error(404, "No photo")
        else:
            self.error(405, "Method unavailable")

    def serve_asset(self, path):
        relative = path.lstrip("/")
        directory = self.server.directory
        file = (directory / (relative or "index.html")).resolve()
        if not file.is_relative_to(directory):
            self.error(404, "File unavailable")
            return
        if not file.is_file() and "." not in Path(relative).name:
            file = directory / "index.html"
        if not file.is_file():
            self.error(404, "File unavailable")
            return
        media = mimetypes.guess_type(file.name)[0] or "application/octet-stream"
        self.send_bytes(200, file.read_bytes(), media)


def list_contacts(client, parameters):
    choices = {
        key: parameters.pop(key)
        for key in ("met", "employer", "relationship", "tag", "city", "hasCustom")
        if key in parameters
    }
    require(all(len(values) == 1 for values in parameters.values()), "Repeated filter")
    query = {key: values[0] for key, values in parameters.items()}
    search = query.pop("q", "")
    archived = query.pop("archived", "false")
    require(archived in {"true", "false"}, "Invalid archive filter")
    days = int(query.pop("days", "30"))
    require(1 <= days <= 366, "Invalid upcoming date range")
    for field in ("starred", "upcoming", "phone_sync", "hasPhoto"):
        if field in query:
            require(query[field] in {"true", "false"}, "Invalid boolean filter")
            query[field] = query[field] == "true"
    if "birthdayMonth" in query:
        query["birthdayMonth"] = int(query["birthdayMonth"])
    records = listed(
        client.search(
            search,
            archived=archived == "true",
            filters=query | choices,
            upcoming_days=days,
        )
    )
    if not query.get("upcoming"):
        return [project(record) for record in records]
    return [
        project(record) | {"upcoming": coming_up(record.data, days)}
        for record in records
    ]


def main(argv=None):
    parser = argparse.ArgumentParser(description="Open the trusted Rolodex Web client")
    parser.add_argument("--dist", type=Path, required=True)
    parser.add_argument("--port", type=int, default=8765)
    args = parser.parse_args(argv)
    try:
        require(0 <= args.port <= 65535, "Invalid browser server port")
        require(
            (args.dist / "index.html").is_file(),
            "Build the web app and point --dist at it",
        )
        client = Client.configured()
        with WebServer(args.port, client, args.dist) as web:
            print(f"Open {web.origin}", flush=True)
            print(f"Local unlock code {web.code}", flush=True)
            web.serve_forever()
    except KeyboardInterrupt:
        return 0
    except (RolodexError, OSError) as error:
        parser.exit(1, f"Rolodex Web could not start. {error}\n")
    return 0
