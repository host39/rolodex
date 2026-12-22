import json
import threading
from contextlib import closing
from datetime import date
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

    def test_an_ended_session_locks(self):
        self.unlock()
        with (
            patch("rolodex.web.now", return_value=self.web.expires),
            patch.object(self.web, "lock", wraps=self.web.lock) as lock,
        ):
            self.request("GET", "/api/contacts", expected=401)
            lock.assert_called_once()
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
        _, body = self.request("GET", "/api/overview")
        duplicate = json.loads(body)["duplicates"][0]
        _, body = self.request(
            "POST",
            "/api/duplicates/plan",
            {"primary": duplicate["left"], "secondary": duplicate["right"]},
        )
        self.assertIn("changes", json.loads(body))
        self.request("POST", "/api/export", {}, expected=400)
        _, body = self.request("POST", "/api/export", {"confirmed": True})
        self.assertEqual(len(json.loads(body)["contacts"]), 3)

    def read(self, path):
        return json.loads(self.request("GET", path)[1])

    def test_overview_links_and_counts(self):
        self.unlock()
        ana = self.client.create({"name": "Ana", "met": "Library", "tags": ["Work"]})
        ben = self.client.create(
            {
                "name": "Ben",
                "met": "library",
                "tags": ["Home"],
                "relationships": [
                    {"type": "Manager", "id": ana.id},
                    {"type": "Aunt", "name": "Cy"},
                ],
            }
        )
        overview = self.read("/api/overview")
        self.assertEqual(overview["facets"]["met"], [{"value": "Library", "count": 2}])
        self.assertEqual(
            [link["label"] for link in overview["links"][ben.id]],
            ["Report of Ana", "Aunt: Cy"],
        )
        incoming = overview["links"][ana.id][0]
        self.assertEqual(
            (incoming["type"], incoming["label"], incoming["owner"]),
            ("Report", "Manager of Ben", ben.id),
        )
        found = self.read("/api/contacts?tag=Work&tag=Home")["records"]
        self.assertEqual([item["id"] for item in found], [ana.id, ben.id])
        self.request("GET", "/api/contacts?starred=true&starred=false", expected=400)

    def test_coming_up_dates(self):
        self.unlock()
        born = date.today().replace(year=2000, day=1)
        self.client.create({"name": "Ana", "dates": {"Birthday": born.isoformat()}})
        found = self.read("/api/contacts?upcoming=true&days=366")["records"]
        event = found[0]["upcoming"][0]
        self.assertEqual(event["label"], "Birthday")
        self.assertEqual(event["years"], int(event["date"][:4]) - 2000)

    def test_merge_moves_links_and_archives(self):
        self.unlock()
        keep = self.client.create({"name": "Lina", "work": "Lead"})
        extra = self.client.create({"name": "Lina", "work": "Chief", "notes": "Hi"})
        link = [{"type": "Friend", "id": extra.id}]
        other = self.client.create({"name": "Bo", "relationships": link})
        body = {
            "primary": keep.id,
            "secondary": extra.id,
            "primaryRevision": 1,
            "secondaryRevision": 1,
        }
        url = "/api/duplicates/merge"
        self.request("POST", url, body, expected=400)
        stale = body | {"primaryRevision": 2, "confirmed": True}
        self.request("POST", url, stale, expected=412)
        self.request("POST", url, body | {"confirmed": True})
        self.assertEqual(
            self.client.get(keep.id).data,
            {"name": "Lina", "work": "Lead", "notes": "Hi"},
        )
        self.assertTrue(self.client.get(extra.id).data["archived"])
        self.assertEqual(
            self.client.get(other.id).data["relationships"],
            [{"type": "Friend", "id": keep.id}],
        )

    def test_export_selection_and_delete(self):
        self.unlock()
        ana = self.client.create({"name": "Ana"})
        link = [{"type": "Friend", "id": ana.id}]
        ben = self.client.create({"name": "Ben", "relationships": link})
        body = {"ids": [ben.id], "confirmed": True}
        _, payload = self.request("POST", "/api/export", body)
        self.assertEqual(
            json.loads(payload)["contacts"][0]["relationships"],
            [{"type": "Friend", "name": "Ana"}],
        )
        path = "/api/contacts/" + ana.id
        self.request("DELETE", path, {"revision": 1}, expected=400)
        confirmed = {"revision": 1, "confirmed": True}
        self.request("DELETE", path, confirmed, expected=400)
        self.client.update(ana.id, 1, {"archived": True})
        self.request("DELETE", path, confirmed | {"revision": 2})
        self.request("GET", path, expected=404)
        overview = self.read("/api/overview")
        self.assertEqual(overview["links"][ben.id][0]["name"], "Unavailable Contact")

    def test_export_and_merge_after_a_deletion(self):
        self.unlock()
        ana = self.client.create({"name": "Ana"})
        cy = self.client.create({"name": "Cy", "archived": True})
        links = [{"type": "Friend", "id": ana.id}, {"type": "Friend", "id": cy.id}]
        ben = self.client.create({"name": "Ben", "relationships": links})
        dana = self.client.create({"name": "Dana"})
        self.client.update(ana.id, 1, {"archived": True})
        self.client.delete(ana.id, 2)

        def export(**choice):
            body = choice | {"confirmed": True}
            _, payload = self.request("POST", "/api/export", body)
            contacts = json.loads(payload)["contacts"]
            return {item["name"]: item["relationships"] for item in contacts}

        everyone = {"Ben": [links[1]], "Cy": [], "Dana": []}
        self.assertEqual(export(), everyone)
        self.assertEqual(export(archived=True), {"Cy": []})
        self.assertEqual(
            export(archived=False),
            {"Ben": [{"type": "Friend", "name": "Cy"}], "Dana": []},
        )
        merge = {"primary": dana.id, "secondary": ben.id, "confirmed": True}
        revisions = {"primaryRevision": 1, "secondaryRevision": 1}
        self.request("POST", "/api/duplicates/merge", merge | revisions)
        self.assertEqual(self.client.get(dana.id).data["relationships"], [links[1]])

    def test_export_a_large_selection(self):
        self.unlock()
        ids = [self.client.create({"name": f"Person {n}"}).id for n in range(60)]
        body = {"ids": ids, "confirmed": True}
        _, payload = self.request("POST", "/api/export", body)
        self.assertEqual(len(json.loads(payload)["contacts"]), 60)
        self.request("POST", "/api/export", body | {"ids": None}, expected=400)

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
