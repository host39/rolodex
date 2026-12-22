import base64
import io
import os
import tempfile
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from unittest.mock import patch
from uuid import uuid4

from PIL import Image
from rolodex import Record, RolodexError
from rolodex.phone import sync


def photo(size):
    output = io.BytesIO()
    exif = Image.Exif()
    exif[270] = "private"
    Image.new("RGB", size).save(output, format="JPEG", exif=exif)
    return {
        "name": "private.jpg",
        "mime": "image/jpeg",
        "data": base64.b64encode(output.getvalue()).decode(),
    }


class Book(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.server.requests.append(self.path)
        if self.server.redirect:
            self.send_response(302)
            self.send_header("Location", "/wrong")
        elif self.path in self.server.cards:
            self.send_response(200)
            self.send_header("ETag", '"current"')
            self.end_headers()
            self.wfile.write(self.server.cards[self.path])
            return
        else:
            self.send_response(404)
        self.end_headers()

    def write(self):
        cards = self.server.cards
        if self.path in cards:
            allowed = self.headers.get("If-Match") == '"current"'
        else:
            allowed = self.headers.get("If-None-Match") == "*"
        self.server.writes += 1
        if not allowed or self.server.race:
            self.send_error(412)
            return
        if self.command == "PUT":
            cards[self.path] = self.rfile.read(int(self.headers["Content-Length"]))
        else:
            del cards[self.path]
        self.send_response(503 if self.server.lost_response else 204)
        self.end_headers()

    do_PUT = do_DELETE = write


class PhoneTests(unittest.TestCase):
    def setUp(self):
        server = self.server = ThreadingHTTPServer(("127.0.0.1", 0), Book)
        server.cards = {"/owner/book/unrelated.vcf": b"Existing"}
        server.requests = []
        server.writes = 0
        server.redirect = server.race = server.lost_response = False
        thread = Thread(target=server.serve_forever, args=(0.01,))
        thread.start()
        self.addCleanup(server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(server.shutdown)
        self.enterContext(
            patch.dict(
                os.environ,
                ROLODEX_CARDDAV_URL=f"http://127.0.0.1:{server.server_port}/owner/book/",
                ROLODEX_CARDDAV_USER="owner",
                ROLODEX_CARDDAV_PASSWORD=uuid4().hex,
            )
        )
        self.state = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.person = {
            "name": "Zoë, 雪",
            "numbers": ["+1 202 555 0100", "123"],
            "phone_sync": True,
        }

    def publish(self, *others):
        people = [Record("person", 1, self.person), *others]
        return sync(people, self.state, source="test")

    def test_selection_and_minimization(self):
        self.person.update(
            notes="private",
            custom={"private": 1},
            attachments=[photo((120, 100))],
            photos=[photo((10, 10)), photo((1000, 500))],
        )
        self.publish(
            Record("other", 1, {"name": "private"}),
            Record("third", 1, {"name": "private", "phone_sync": 1}),
        )
        self.assertEqual(len(self.server.requests), 1)
        card = self.server.cards[self.server.requests[0]]
        self.assertLessEqual(max(map(len, card.splitlines())), 75)
        lines = card.replace(b"\r\n ", b"").decode().splitlines()
        self.assertEqual(
            [line.split(":")[0] for line in lines],
            [
                "BEGIN",
                "VERSION",
                "UID",
                "FN",
                "N",
                "PHOTO;ENCODING=b;TYPE=JPEG",
                "TEL",
                "TEL",
                "END",
            ],
        )
        self.assertIn(r"FN:Zoë\, 雪", lines)
        self.assertIn("TEL:123", lines)
        raw = base64.b64decode(lines[5].split(":")[1], validate=True)
        self.assertNotIn(b"private", raw)
        self.assertEqual(Image.open(io.BytesIO(raw)).size, (720, 360))
        self.publish()
        self.assertEqual(self.server.writes, 1)
        self.person["numbers"] = ["123"]
        self.publish()
        self.assertEqual(self.server.writes, 2)
        self.person["archived"] = True
        self.publish()
        self.person["archived"] = False
        self.publish()
        self.person["phone_sync"] = False
        self.publish()
        self.assertEqual(self.server.writes, 5)
        self.assertEqual(self.server.cards, {"/owner/book/unrelated.vcf": b"Existing"})

    def test_unreadable_photo_is_left_out(self):
        broken = {"name": "x.png", "mime": "image/png", "data": "YWJj"}
        self.person["photos"] = [broken]
        self.publish()
        card = next(
            card for path, card in self.server.cards.items() if "unrelated" not in path
        )
        self.assertNotIn(b"PHOTO", card)

    def test_deleted_contact_leaves_the_phone(self):
        self.publish()
        others = [Record("11111111-1111-4111-8111-111111111111", 1, {"name": "Kim"})]
        self.assertEqual(sync([], self.state, source="test")["removed"], 0)
        path = self.server.requests[-1]
        card = self.server.cards[path]
        self.server.cards[path] = b"Edited on the phone"
        with self.assertRaisesRegex(RolodexError, "conflict"):
            sync(others, self.state, source="test")
        self.server.cards[path] = card
        self.assertEqual(sync(others, self.state, source="test")["removed"], 1)
        self.assertEqual(self.server.cards, {"/owner/book/unrelated.vcf": b"Existing"})
        sync(others, self.state, source="test")
        self.assertEqual(self.server.writes, 2)

    def test_remote_edit_and_race(self):
        self.publish()
        path = self.server.requests[-1]
        self.person["name"] = "Updated"
        self.server.race = True
        with self.assertRaisesRegex(RolodexError, "conflict"):
            self.publish()
        self.server.race = False
        self.server.cards[path] = b"Other"
        with self.assertRaisesRegex(RolodexError, "conflict"):
            self.publish()
        self.person["phone_sync"] = False
        with self.assertRaisesRegex(RolodexError, "conflict"):
            self.publish()
        self.assertEqual(self.server.cards[path], b"Other")

    def test_retry_after_partial_write(self):
        self.server.lost_response = True
        with self.assertRaisesRegex(RolodexError, "503"):
            self.publish()
        self.server.lost_response = False
        self.publish()
        self.assertEqual(self.server.writes, 1)
        self.person["phone_sync"] = False
        self.publish()
        self.assertEqual(len(self.server.cards), 1)

    def test_destination_and_redirect(self):
        self.server.redirect = True
        with self.assertRaisesRegex(RolodexError, "302"):
            self.publish()
        self.assertEqual(len(self.server.requests), 1)
        for url in (
            "http://example.org/u/book/",
            "https://user:pass@example.org/u/book/",
            "https://example.org/",
        ):
            os.environ["ROLODEX_CARDDAV_URL"] = url
            with self.assertRaises(RolodexError):
                self.publish()
        self.assertEqual(self.server.writes, 0)
