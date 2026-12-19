import json
import threading
from contextlib import closing
from http.client import HTTPConnection
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from rolodex.web import WebServer
from test_client import Service


class WebTests(Service):
    def setUp(self):
        super().setUp()
        directory = self.enterContext(TemporaryDirectory())
        Path(directory, "index.html").write_text("<html>Rolodex</html>")
        self.web = self.enterContext(WebServer(0, self.client, Path(directory)))
        thread = threading.Thread(target=self.web.serve_forever)
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(self.web.shutdown)
        self.cookie = ""

    def request(self, method, path, body=None, expected=200, **headers):
        with closing(HTTPConnection("127.0.0.1", self.web.server_port)) as conn:
            headers = {
                "Cookie": self.cookie,
                "Origin": self.web.origin,
                "Content-Type": "application/json",
            } | headers
            conn.request(
                method, path, None if body is None else json.dumps(body), headers
            )
            with conn.getresponse() as response:
                self.assertEqual(response.status, expected, path)
                return response.getheader("Set-Cookie"), response.read()

    def unlock(self):
        cookie, body = self.request("POST", "/api/session", {"code": self.web.code})
        self.assertIn("HttpOnly", cookie)
        self.assertIn("SameSite=Strict", cookie)
        self.assertTrue(json.loads(body)["unlocked"])
        self.cookie = cookie.split(";")[0]

    def test_access_boundary(self):
        self.request("GET", "/", Host="untrusted.example", expected=403)
        self.request(
            "POST",
            "/api/session",
            {"code": self.web.code},
            Origin="https://untrusted.example",
            expected=403,
        )
        self.request("GET", "/api/contacts", expected=401)
        self.request("POST", "/api/session", {"code": "wrong"}, expected=401)
        self.unlock()
        self.request("GET", "/api/contacts")
        self.request("DELETE", "/api/session")
        self.request("GET", "/api/contacts", expected=401)

    def test_contact_workflow(self):
        self.unlock()
        data = {"name": "Sam", "met": "West Library", "notes": "Private"}
        _, body = self.request("POST", "/api/contacts", {"data": data}, expected=201)
        record = json.loads(body)
        path = "/api/contacts/" + record["id"]
        _, body = self.request("GET", "/api/contacts?q=library")
        self.assertNotIn("notes", json.loads(body)["records"][0]["data"])
        self.request("PATCH", path, {"revision": 1, "changes": {"archived": True}})
        self.request(
            "PATCH", path, {"revision": 1, "changes": {"archived": False}}, expected=412
        )
        _, body = self.request("GET", "/api/contacts?archived=true")
        self.assertEqual(json.loads(body)["records"][0]["data"]["name"], "Sam")
        self.request("PATCH", path, {"revision": 2, "changes": {"archived": False}})
        _, body = self.request("GET", path)
        self.assertEqual(json.loads(body)["data"], data | {"archived": False})

    def test_filters_and_confirmed_transfer(self):
        self.unlock()
        self.client.create({"name": "Sam", "starred": True, "tags": ["Work"]})
        self.client.create({"name": "Vale", "tags": ["Work"]})
        _, body = self.request("GET", "/api/contacts?starred=true&tag=Work")
        self.assertEqual(
            [row["data"]["name"] for row in json.loads(body)["records"]], ["Sam"]
        )

        details = {"text": "Name,Phone\nSam,55512345\n"}
        _, payload = self.request("POST", "/api/import/preview", details)
        preview = json.loads(payload)
        self.assertEqual(preview["count"], 1)
        self.request(
            "POST",
            "/api/import/apply",
            details | {"digest": preview["digest"]},
            expected=400,
        )
        self.request(
            "POST",
            "/api/import/apply",
            details | {"digest": preview["digest"], "confirmed": True},
            expected=201,
        )
        _, body = self.request("GET", "/api/duplicates")
        duplicate = json.loads(body)["pairs"][0]
        _, body = self.request(
            "POST",
            "/api/duplicates/plan",
            {"primary": duplicate["left"], "secondary": duplicate["right"]},
        )
        self.assertIn("changes", json.loads(body))
        self.request("POST", "/api/export", {}, expected=400)
        _, body = self.request("POST", "/api/export", {"confirmed": True})
        self.assertEqual(len(json.loads(body)["contacts"]), 3)

    def test_review_unverified_proposal(self):
        self.unlock()
        record = self.client.create({"name": "Sam", "met": "Library"})
        data = {
            "text": json.dumps(
                {
                    "status": "unverified_proposal",
                    "id": record.id,
                    "revision": record.revision,
                    "changes": {"met": "Museum"},
                }
            )
        }
        proposal_url = "/api/proposals/"
        self.request("POST", proposal_url + "preview", data, expected=400)
        with patch.dict(
            "os.environ",
            {
                "ROLODEX_MCP_IDS": record.id,
                "ROLODEX_MCP_FIELDS": "met",
            },
        ):
            _, body = self.request("POST", proposal_url + "preview", data)
            self.assertEqual(json.loads(body)["current"], {"met": "Library"})
            self.request("POST", proposal_url + "apply", data, expected=400)
            self.assertEqual(self.client.get(record.id), record)
            self.request("POST", proposal_url + "apply", data | {"confirmed": True})
            self.request(
                "POST", proposal_url + "apply", data | {"confirmed": True}, expected=412
            )
            self.assertEqual(self.client.get(record.id).data["met"], "Museum")
