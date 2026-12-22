import base64
import io
import json
import os
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from unittest.mock import patch
from uuid import uuid4

from PIL import Image
from rolodex import Client, Conflict, NotFound, RolodexError, validate
from rolodex.cli import main
from rolodex.summaries import summarize


def contact():
    photo = io.BytesIO()
    Image.new("RGB", (100, 100)).save(photo, format="JPEG")
    return {
        "name": "Alice",
        "met": "Station café",
        "numbers": ["+1 202 555 0101"],
        "employer": "Example",
        "work": "Designer",
        "likes": ["Coffee"],
        "dislikes": ["Tea"],
        "notes": "Private note",
        "tags": ["Work"],
        "custom": {"gift": "Puzzle"},
        "dates": {"birthday": "1980-02-29"},
        "profiles": ["https://example.org/alice"],
        "relationships": [{"type": "friend", "name": "Bo"}],
        "photos": [
            {
                "name": "face.jpg",
                "mime": "image/jpeg",
                "data": base64.b64encode(photo.getvalue()).decode(),
            }
        ],
        "attachments": [{"name": "menu.txt", "mime": "text/plain", "data": "YWJj"}],
        "phone_sync": True,
    }


def light(record):
    """The record as a search returns it, without file contents."""
    return summarize(record).record


class Storage(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def respond(self, status, body=b"", revision=None):
        self.send_response(status)
        if revision is not None:
            self.send_header("ETag", f'"{revision}"')
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.headers.get("Authorization") != "Bearer " + self.server.token:
            return self.respond(401)
        if self.server.redirect:
            self.send_response(302)
            self.send_header("Location", "/redirect")
            self.end_headers()
            self.server.redirect = False
            return
        if self.path == "/v1/records" or self.path.startswith("/v1/records?after="):
            after = self.path.partition("?after=")[2]
            ids = sorted(path.split("/")[-1] for path in self.server.records)
            page = [identifier for identifier in ids if identifier > after][:1]
            entries = [
                {
                    "id": identifier,
                    "revision": self.server.records["/v1/records/" + identifier][0],
                }
                for identifier in page
            ]
            return self.respond(200, json.dumps({"records": entries}).encode())
        self.server.reads.append(self.path)
        if self.path not in self.server.records:
            return self.respond(404)
        revision, body = self.server.records[self.path]
        self.respond(200, body, revision)

    def do_PUT(self):
        if self.headers.get("Authorization") != "Bearer " + self.server.token:
            return self.respond(401)
        revision = self.server.records.get(self.path, (0, None))[0]
        if self.server.conflict or self.headers["If-Match"] != f'"{revision}"':
            return self.respond(412)
        if self.headers["Content-Type"] != "application/octet-stream":
            return self.respond(415)
        body = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.records[self.path] = revision + 1, body
        self.respond(204, revision=revision + 1)

    def do_DELETE(self):
        if self.headers.get("Authorization") != "Bearer " + self.server.token:
            return self.respond(401)
        revision = self.server.records.get(self.path, (0, None))[0]
        if self.headers["If-Match"] != f'"{revision}"':
            return self.respond(412)
        del self.server.records[self.path]
        self.respond(204)


class Service(unittest.TestCase):
    def setUp(self):
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Storage)
        self.server.records = {}
        self.server.reads = []
        self.server.token = uuid4().hex
        self.server.redirect = self.server.conflict = False
        self.url = f"http://127.0.0.1:{self.server.server_port}"
        thread = Thread(target=self.server.serve_forever, args=(0.01,))
        thread.start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)
        self.key = os.urandom(32)
        self.client = Client(self.url, self.server.token, self.key)


class ClientTests(Service):
    def test_full_record(self):
        original = contact()
        record = self.client.create(original)
        self.assertEqual(self.client.get(record.id).data, original)
        path = "/v1/records/" + record.id
        encrypted = self.server.records[path][1]
        for private in ("Alice", "Station", "Private note", "Puzzle", "birthday"):
            self.assertNotIn(private.encode(), encrypted)
        partner = self.client.create({"name": "Dee"})
        links = [{"type": "spouse", "id": partner.id}, *original["relationships"]]
        updated = self.client.update(record.id, 1, {"relationships": links})
        self.assertEqual(updated.revision, 2)
        self.assertEqual(updated.data, original | {"relationships": links})
        self.assertEqual(
            self.client.links(record.id),
            [{"type": "spouse", "id": partner.id, "name": "Dee"}, links[1]],
        )
        with self.assertRaises(Conflict):
            self.client.update(record.id, 1, {"name": "Stale"})
        self.server.conflict = True
        with self.assertRaises(Conflict):
            self.client.update(record.id, 2, {"name": "Race"})
        self.assertEqual(self.client.get(record.id), updated)

    def test_vault_key_binding(self):
        existing = self.client.create({"name": "Existing contact"})
        other = Client(self.url, self.server.token, os.urandom(32))
        with self.assertRaisesRegex(RolodexError, "authentication failed"):
            other.create({"name": "Wrong vault key"})
        self.assertEqual(list(self.client.records()), [existing])

    def test_clear_fields_and_validate_links(self):
        record = self.client.create({"name": "Sample", "notes": "Remove this"})
        cleared = self.client.update(record.id, record.revision, {"notes": None})
        self.assertEqual(cleared.data, {"name": "Sample"})
        for changes in ({"name": None}, {"unknown": None}):
            with self.assertRaises(RolodexError):
                self.client.update(record.id, cleared.revision, changes)
        with self.assertRaises(NotFound):
            self.client.update(
                record.id,
                cleared.revision,
                {"relationships": [{"type": "friend", "id": str(uuid4())}]},
            )
        self.assertEqual(self.client.get(record.id), cleared)

    def test_delete_needs_an_archived_current_record(self):
        record = self.client.create({"name": "Old", "relationships": []})
        friend = self.client.create(
            {"name": "Ana", "relationships": [{"type": "Friend", "id": record.id}]}
        )
        with self.assertRaisesRegex(RolodexError, "Archive"):
            self.client.delete(record.id, 1)
        archived = self.client.update(record.id, 1, {"archived": True})
        self.assertIn("archived_on", archived.data)
        with self.assertRaises(Conflict):
            self.client.delete(record.id, 1)
        self.client.delete(record.id, archived.revision)
        with self.assertRaises(NotFound):
            self.client.get(record.id)
        self.assertTrue(self.client.links(friend.id)[0]["missing"])
        links = [*friend.data["relationships"], {"type": "Friend", "name": "Bo"}]
        self.client.update(friend.id, 1, {"relationships": links})

    def test_authentication(self):
        record = self.client.create({"name": "Secret"})
        path = "/v1/records/" + record.id
        other = str(uuid4())
        revision, body = self.server.records[path]
        self.server.records["/v1/records/" + other] = revision, body
        with self.assertRaises(RolodexError):
            self.client.get(other)
        with self.assertRaises(RolodexError):
            Client(self.url, self.server.token, os.urandom(32)).get(record.id)
        for invalid in [(2, body), (1, body[:-1]), (1, b"")]:
            self.server.records[path] = invalid
            with self.assertRaises(RolodexError):
                self.client.get(record.id)

    def test_denied(self):
        with self.assertRaises(NotFound):
            self.client.get(str(uuid4()))
        with self.assertRaises(RolodexError):
            Client(self.url, uuid4().hex, os.urandom(32)).create({"name": "No"})
        self.server.redirect = True
        with self.assertRaisesRegex(RolodexError, "302"):
            self.client.get(str(uuid4()))
        for url in [
            "http://example.org",
            "http://127.0.0.1@example.org",
            "https://example.org/?token=secret",
        ]:
            with self.assertRaises(RolodexError):
                Client(url, self.server.token, os.urandom(32))

    def test_invalid_inputs(self):
        for change in [
            {"name": ""},
            {"name": None},
            {"numbers": ["abc"]},
            {"dates": {"born": "1981-02-29"}},
            {"phone_sync": 1},
            {"profiles": ["javascript:alert(1)"]},
            {"profiles": ["https://:443"]},
            {"tags": ["A"] * 101},
            {"custom": {"gift": 42}},
            {"feed": []},
            {"relationships": [{"type": "friend", "id": "../unsafe"}]},
            {"relationships": [{"type": "friend", "name": "Bob", "id": str(uuid4())}]},
            {"photos": [{"mime": "image/gif", "name": "x.gif", "data": "YWJj"}]},
            {"attachments": [{"mime": "text/plain", "name": "../x", "data": "YWJj"}]},
            {"attachments": [{"mime": "text/plain", "name": "x", "data": "invalid%"}]},
            {
                "attachments": [
                    {
                        "mime": "text/plain",
                        "name": "x",
                        "data": "A" * (16 * 1024 * 1024),
                    }
                ]
            },
        ]:
            with (
                self.subTest(field=next(iter(change))),
                self.assertRaises(RolodexError),
            ):
                validate({"name": "Alice", **change})

    def test_cli(self):
        with tempfile.TemporaryDirectory() as directory:
            key = Path(directory) / "key"
            env = {
                "ROLODEX_URL": self.url,
                "ROLODEX_KEY_FILE": str(key),
                "ROLODEX_TOKEN": self.server.token,
            }
            with patch.dict(os.environ, env), redirect_stderr(io.StringIO()) as errors:
                self.assertEqual(main(["init"]), 0)
                self.assertEqual(key.stat().st_mode & 0o777, 0o600)
                self.assertEqual(main(["init"]), 1)
                with (
                    patch(
                        "sys.stdin",
                        io.TextIOWrapper(io.BytesIO(json.dumps(contact()).encode())),
                    ),
                    redirect_stdout(io.StringIO()) as output,
                ):
                    self.assertEqual(main(["create"]), 0)
                    created = json.loads(output.getvalue())
                with redirect_stdout(io.StringIO()) as output:
                    self.assertEqual(main(["show", created["id"]]), 0)
                    self.assertEqual(json.loads(output.getvalue())["data"], contact())
                key.chmod(0o644)
                self.assertEqual(main(["show", created["id"]]), 1)
                self.assertNotIn("Alice", errors.getvalue())


class SearchTests(Service):
    def test_search_archive_restore(self):
        record = self.client.create(contact())
        self.client.create({"name": "Bo"})
        for query in (
            "STATION",
            "café Work",
            "friend",
            "Puzzle",
            "gift",
            "Private",
            "202555",
            "Alice",
            "menu.txt",
            "1980-02",
        ):
            with self.subTest(query=query):
                self.assertEqual(list(self.client.search(query)), [light(record)])
        self.assertEqual(list(self.client.search("YWJj")), [])
        archived = self.client.update(record.id, 1, {"archived": True})
        self.assertEqual([entry.data["name"] for entry in self.client.search()], ["Bo"])
        self.assertEqual(list(self.client.search("station")), [])
        self.assertEqual(
            list(self.client.search("station", archived=True)), [light(archived)]
        )
        restored = self.client.update(record.id, 2, {"archived": False})
        self.assertEqual(restored.data, contact() | {"archived": False})
        self.assertEqual(list(self.client.search("station")), [light(restored)])
        self.assertEqual(list(self.client.search(archived=True)), [])

    def test_listing_and_commands(self):
        record = self.client.create({"name": "Zed"})
        self.client.create({"name": "Ana"})
        with patch.object(Client, "configured", return_value=self.client):
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(main(["search"]), 0)
                self.assertEqual(
                    [entry["name"] for entry in json.loads(output.getvalue())],
                    ["Ana", "Zed"],
                )
            with redirect_stdout(io.StringIO()):
                self.assertEqual(main(["archive", record.id, "1"]), 0)
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(main(["search", "--archived"]), 0)
                self.assertEqual(json.loads(output.getvalue())[0]["id"], record.id)
            with redirect_stdout(io.StringIO()):
                self.assertEqual(main(["restore", record.id, "2"]), 0)
            self.assertEqual(len(list(self.client.search())), 2)

    def test_nonadvancing_page(self):
        record = self.client.create({"name": "Ana"})
        body = json.dumps({"records": [{"id": record.id, "revision": 1}]}).encode()
        with (
            patch.object(self.client, "_request", return_value=(None, body)),
            patch.object(self.client, "get", return_value=record),
        ):
            records = self.client.records()
            self.assertEqual(next(records), record)
            with self.assertRaises(RolodexError):
                next(records)

    def test_deletion_during_a_full_read(self):
        kept = self.client.create({"name": "Ana"})
        gone = str(uuid4())
        with patch.object(
            self.client, "_versions", return_value=[(gone, 1), (kept.id, 1)]
        ):
            self.assertEqual(list(self.client.records()), [kept])


def picture(form, mime, **options):
    photo = io.BytesIO()
    Image.new("RGB", (64, 32), "red").save(photo, format=form, **options)
    data = base64.b64encode(photo.getvalue()).decode()
    return {"name": "photo", "mime": mime, "data": data}


class PhotoTests(Service):
    def test_damaged_metadata_and_depth_maps(self):
        second = [Image.new("RGB", (64, 32))]
        for photo in (
            picture("PNG", "image/png", exif=b"garbage!!"),
            picture("WEBP", "image/webp", exif=b"Exif\0\0garbage!!"),
            picture("MPO", "image/jpeg", save_all=True, append_images=second),
        ):
            with self.subTest(mime=photo["mime"]):
                record = self.client.create({"name": "Ana", "photos": [photo]})
                other = Client(self.url, self.server.token, self.key)
                self.assertEqual(other.get(record.id), record)
                self.assertTrue(other.thumbnail(record.id))

    def test_new_photos_must_decode(self):
        broken = {"name": "x.png", "mime": "image/png", "data": "YWJj"}
        record = self.client.create({"name": "Ana"})
        for save in (
            lambda: self.client.create({"name": "Bo", "photos": [broken]}),
            lambda: self.client.update(record.id, 1, {"photos": [broken]}),
        ):
            with self.assertRaisesRegex(RolodexError, "Invalid photo"):
                save()

    def test_a_photo_only_another_device_decodes(self):
        broken = {"name": "x.png", "mime": "image/png", "data": "YWJj"}
        with patch("rolodex.model.images.check"):
            record = self.client.create({"name": "Ana", "photos": [broken]})
        other = Client(self.url, self.server.token, self.key)
        self.assertEqual([item.id for item in other.search()], [record.id])
        self.assertIsNone(other.thumbnail(record.id))
        saved = other.update(record.id, 1, {"notes": "Hi"})
        self.assertEqual(saved.data["photos"], [broken])


class SummaryTests(Service):
    def names(self, client):
        return sorted(record.data["name"] for record in client.summaries())

    def test_reads_only_changes(self):
        record = self.client.create(contact())
        other = Client(self.url, self.server.token, self.key)
        self.assertEqual(self.names(other), ["Alice"])
        self.server.reads.clear()
        self.assertEqual(self.names(other), ["Alice"])
        self.assertEqual(self.server.reads, [])
        self.client.update(record.id, 1, {"name": "Alicia"})
        self.client.create({"name": "Bo"})
        self.server.reads.clear()
        self.assertEqual(self.names(other), ["Alicia", "Bo"])
        self.assertEqual(len(self.server.reads), 2)
        self.client.update(record.id, 2, {"archived": True})
        self.client.delete(record.id, 3)
        self.assertEqual(self.names(other), ["Bo"])
        self.assertIsNone(other.thumbnail(self.client.create({"name": "Cy"}).id))

    def test_sealed_file_survives_a_restart(self):
        path = Path(self.enterContext(tempfile.TemporaryDirectory()), "summaries")
        self.client.create(contact())
        first = Client(self.url, self.server.token, self.key, path)
        summaries = first.summaries()
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        self.assertNotIn(b"Alice", path.read_bytes())
        self.server.reads.clear()
        again = Client(self.url, self.server.token, self.key, path)
        self.assertEqual(again.summaries(), summaries)
        self.assertEqual(self.server.reads, [])
        path.write_bytes(path.read_bytes()[:-1] + b"x")
        damaged = Client(self.url, self.server.token, self.key, path)
        self.assertEqual(damaged.summaries(), summaries)

    def test_failed_read_continues(self):
        for name in ("Ana", "Bo", "Cy"):
            self.client.create({"name": name})
        other = Client(self.url, self.server.token, self.key)
        path = max(self.server.records)
        revision, body = self.server.records[path]
        self.server.records[path] = revision, body[:-1]
        with self.assertRaises(RolodexError):
            other.summaries()
        self.server.records[path] = revision, body
        self.server.reads.clear()
        self.assertEqual(self.names(other), ["Ana", "Bo", "Cy"])
        self.assertEqual(self.server.reads, [path])

    def test_thumbnail_is_small_upright_and_clean(self):
        source = Image.new("RGB", (1200, 600), "red")
        details = Image.Exif()
        details[0x0112] = 6
        details[0x010E] = "Private place"
        photo = io.BytesIO()
        source.save(photo, format="JPEG", exif=details)
        media = {
            "name": "face.jpg",
            "mime": "image/jpeg",
            "data": base64.b64encode(photo.getvalue()).decode(),
        }
        record = self.client.create({"name": "Ana", "photos": [media]})
        small = self.client.thumbnail(record.id)
        self.assertNotIn(b"Private place", small)
        with Image.open(io.BytesIO(small)) as image:
            self.assertEqual((image.format, image.size), ("JPEG", (128, 256)))
