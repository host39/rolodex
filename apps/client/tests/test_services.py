import json
import unittest
from datetime import date, timedelta
from unittest.mock import patch
from uuid import uuid4

from rolodex import Record, RolodexError
from rolodex.filters import upcoming_dates
from rolodex.review import duplicates, merge_plan
from rolodex.transfer import apply_import, export_json, preview_import
from test_client import Service, contact, light


class DateTests(unittest.TestCase):
    def test_upcoming_dates(self):
        today = date(2024, 12, 20)
        dates = {
            "Birthday": "1990-01-03",
            "Work anniversary": "2020-12-20",
            "Meeting": "2025-01-19",
            "Old Meeting": "2010-01-01",
            "Later": "2025-01-20",
            "Future birthday": "2026-01-11",
        }
        self.assertEqual(
            upcoming_dates({"dates": dates}, today=today),
            [
                {"label": "Work anniversary", "date": "2024-12-20"},
                {"label": "Birthday", "date": "2025-01-03"},
                {"label": "Meeting", "date": "2025-01-19"},
            ],
        )
        self.assertEqual(
            upcoming_dates({"dates": dates}, today=today, days=90)[-1]["label"], "Later"
        )
        self.assertEqual(
            upcoming_dates(contact(), today=date(2025, 2, 20)),
            [{"label": "birthday", "date": "2025-02-28"}],
        )
        self.assertEqual(
            upcoming_dates(contact(), today=date(2024, 2, 20)),
            [{"label": "birthday", "date": "2024-02-29"}],
        )


class FilterTests(Service):
    def test_combine_filters(self):
        first = self.client.create(
            contact()
            | {"starred": True, "custom": {"City": "Oslo", "Gift Ideas": "Puzzle"}}
        )
        other = self.client.create({"name": "Other"})
        filters = {
            "starred": True,
            "met": "Station Café",
            "tag": "work",
            "employer": "Example",
            "relationship": "Friend",
            "phone_sync": True,
            "hasPhoto": True,
            "city": "Oslo",
            "birthdayMonth": 2,
            "hasCustom": "gift ideas",
        }
        self.assertEqual(
            list(self.client.search("Puzzle", filters=filters)), [light(first)]
        )
        for key, value in filters.items():
            with self.subTest(key=key):
                self.assertEqual(
                    list(self.client.search(filters={key: value})), [light(first)]
                )
        self.assertEqual(
            list(
                self.client.search(
                    filters={"starred": False, "phone_sync": False, "hasPhoto": False}
                )
            ),
            [other],
        )
        self.assertEqual(
            list(self.client.search(filters={"starred": True, "tag": "Other"})), []
        )
        archived = self.client.update(first.id, 1, {"archived": True})
        self.assertEqual(list(self.client.search(filters=filters)), [])
        self.assertEqual(
            list(self.client.search(filters=filters, archived=True)), [light(archived)]
        )
        upcoming = self.client.create(
            {
                "name": "Event",
                "dates": {"Meeting": (date.today() + timedelta(days=40)).isoformat()},
            }
        )
        self.assertEqual(list(self.client.search(filters={"upcoming": True})), [])
        self.assertEqual(
            list(self.client.search(filters={"upcoming": True}, upcoming_days=90)),
            [upcoming],
        )

    def test_invalid_filters(self):
        for value in (
            {"tag": []},
            {"starred": 1},
            {"other": True},
            {"tag": " "},
            {"birthdayMonth": 13},
            {"birthdayMonth": True},
            [],
        ):
            with self.subTest(filters=value), self.assertRaises(RolodexError):
                list(self.client.search(filters=value))
        with self.assertRaises(RolodexError):
            self.client.create({"name": "One", "starred": 1})


class TransferTests(Service):
    def test_transfer_with_links(self):
        first = self.client.create(contact() | {"starred": True})
        second = self.client.create(
            {"name": "Bo", "relationships": [{"type": "friend", "id": first.id}]}
        )
        first = self.client.update(
            first.id,
            first.revision,
            {"relationships": [{"type": "friend", "id": second.id}]},
        )
        with self.assertRaises(RolodexError):
            export_json([first, second])
        text = export_json([first, second], confirmed=True)
        preview = preview_import(text)
        self.assertEqual(preview["count"], 2)
        self.assertEqual(preview["names"], ["Alice", "Bo"])
        for body, consent in [(text, False), (text, 1), (text + " ", True)]:
            with self.assertRaises(RolodexError):
                apply_import(self.client, body, preview["digest"], confirmed=consent)
        self.assertEqual(len(list(self.client.records())), 2)
        created = apply_import(self.client, text, preview["digest"], confirmed=True)
        self.assertEqual(len(created), 2)
        self.assertEqual(self.client.get(first.id), first)
        self.assertEqual(self.client.get(second.id), second)
        one, two = map(self.client.get, created)
        self.assertFalse(one.data.get("phone_sync", False))
        self.assertEqual(one.data["photos"], first.data["photos"])
        self.assertTrue(one.data["starred"])
        self.assertEqual(one.data["relationships"], [{"type": "friend", "id": two.id}])
        self.assertEqual(two.data["relationships"], [{"type": "friend", "id": one.id}])

    def test_invalid_import(self):
        for text in (
            "",
            "{}",
            '{"contacts":[{"name":"A","name":"B"}]}',
            '{"contacts":[{"name":"Ok"},{"name":"Bad","extra":1}]}',
            json.dumps(
                {
                    "contacts": [
                        {
                            "name": "A",
                            "relationships": [{"id": str(uuid4()), "type": "friend"}],
                        }
                    ]
                }
            ),
        ):
            with self.subTest(text=text), self.assertRaises(RolodexError):
                preview_import(text)
        self.assertEqual(self.server.records, {})

    def test_partial_failure(self):
        text = '{"contacts":[{"name":"One"},{"name":"Two"}]}'
        preview = preview_import(text)
        with (
            patch.object(
                self.client,
                "create",
                side_effect=[
                    Record(str(uuid4()), 1, {"name": "One"}),
                    RolodexError("Lost connection"),
                ],
            ),
            self.assertRaisesRegex(RolodexError, "1 of 2"),
        ):
            apply_import(self.client, text, preview["digest"], confirmed=True)


class ReviewTests(unittest.TestCase):
    def test_duplicates_and_merge(self):
        primary = Record(
            str(uuid4()),
            1,
            {
                "name": "Alice",
                "numbers": ["+1 202 555 0101"],
                "custom": {"Email": "one@example.org"},
                "tags": ["Friends"],
            },
        )
        secondary = Record(
            str(uuid4()),
            2,
            {
                "name": "Al",
                "numbers": ["+12025550101"],
                "met": "Here",
                "custom": {"Email": "ONE@example.org", "City": "Berlin"},
                "tags": ["Friends", "Work"],
                "phone_sync": True,
                "relationships": [{"type": "friend", "id": primary.id}],
            },
        )
        archived = Record(str(uuid4()), 1, {"name": "Alice", "archived": True})
        matches = duplicates([primary, secondary, archived])
        self.assertEqual(len(matches), 1)
        self.assertEqual(
            {matches[0]["left"], matches[0]["right"]}, {primary.id, secondary.id}
        )
        self.assertEqual(len(matches[0]["reasons"]), 2)
        plan = merge_plan(primary, secondary)
        self.assertEqual(
            plan["changes"],
            {
                "met": "Here",
                "tags": ["Friends", "Work"],
                "custom": {"Email": "one@example.org", "City": "Berlin"},
            },
        )
        self.assertIn("name", plan["conflicts"])
        self.assertEqual(primary.data["tags"], ["Friends"])
        self.assertNotIn("City", primary.data["custom"])
        for invalid in (primary, archived):
            with self.assertRaises(RolodexError):
                merge_plan(primary, invalid)


class InterchangeTests(Service):
    def test_csv_columns(self):
        text = (
            "\ufeffGiven Name,Family Name,E-mail 1 - Value,Phone 1 - Value,Company,Title,Home City,Birthday,Where Met,Notes,phone_sync\r\n"
            'Sam,Brown,sam@example.org,+12025550111,"Books, Inc.",Manager,Leeds,20000115,Library,Private,true\r\n'
        )
        preview = preview_import(text)
        self.assertEqual(preview["format"], "CSV")
        self.assertEqual(preview["names"], ["Sam Brown"])
        self.assertTrue(preview["warnings"])
        self.assertEqual(self.server.records, {})
        identifiers = apply_import(self.client, text, preview["digest"], confirmed=True)
        self.assertEqual(
            self.client.get(identifiers[0]).data,
            {
                "name": "Sam Brown",
                "numbers": ["+12025550111"],
                "dates": {"Birthday": "2000-01-15"},
                "custom": {"Email": "sam@example.org", "City": "Leeds"},
                "met": "Library",
                "employer": "Books, Inc.",
                "work": "Manager",
            },
        )

    def test_vcards(self):
        text = (
            "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Park\\, Jo\r\n an\r\n"
            "item1.TEL;VALUE=uri:tel:+12025550111\r\nEMAIL:jo@example.org\r\n"
            "ORG:Library;Department\r\nTITLE:Manager\r\nBDAY:2000-01-15\r\n"
            "PHOTO:https://invalid.example.org/image.jpg\r\nNOTE:Private\r\nEND:VCARD\r\n"
            "BEGIN:VCARD\nVERSION:3.0\nFN:Leo\nEND:VCARD\n"
        )
        preview = preview_import(text)
        self.assertEqual(preview["format"], "vCard")
        self.assertEqual(preview["names"], ["Park, Joan", "Leo"])
        identifiers = apply_import(self.client, text, preview["digest"], confirmed=True)
        self.assertEqual(
            self.client.get(identifiers[0]).data,
            {
                "name": "Park, Joan",
                "numbers": ["+12025550111"],
                "dates": {"Birthday": "2000-01-15"},
                "custom": {"Email": "jo@example.org"},
                "employer": "Library",
                "work": "Manager",
            },
        )

    def test_malformed_and_oversized_files(self):
        for text in (
            "BEGIN:VCARD\nVERSION:2.1\nFN:Max\nEND:VCARD",
            "BEGIN:VCARD\nVERSION:3.0\nFN:Max",
            "BEGIN:VCARD\nVERSION:4.0\nFN;ENCODING=B:QQ==\nEND:VCARD",
            "Name,Email\nMax",
            "Name\nMax\nBad,extra",
            'Name\n"Broken',
            "Name\n" + "X\n" * 1001,
            "Name\n" + "X" * (2 * 1024 * 1024),
            '{"contacts":[{"name":"A","starred":"yes"}]}',
            '{"contacts":[{"name":"A","name":"B"}]}',
        ):
            with self.subTest(sample=text[:40]), self.assertRaises(RolodexError):
                preview_import(text)
        self.assertEqual(self.server.records, {})

    def test_linkage_failure(self):
        person = self.client.create({"name": "One"})
        related = self.client.create(
            {"name": "Two", "relationships": [{"type": "friend", "id": person.id}]}
        )
        with self.assertRaises(RolodexError):
            export_json([related], confirmed=True)
        text = export_json([person, related], confirmed=True)
        with (
            patch.object(
                self.client, "update", side_effect=RolodexError("lost connection")
            ),
            self.assertRaisesRegex(RolodexError, "2 of 2"),
        ):
            apply_import(
                self.client, text, preview_import(text)["digest"], confirmed=True
            )
        self.assertEqual(len(list(self.client.records())), 4)
