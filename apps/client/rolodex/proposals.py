"""Local access policy and one-shot owner review. MCP cannot call the review CLI."""

import json
import os
import sys

from .client import Client, Conflict, search_terms
from .model import RolodexError, check_id, encode, parse_object, require

AVAILABLE = {
    "name",
    "work",
    "employer",
    "met",
    "numbers",
    "profiles",
    "likes",
    "dislikes",
    "tags",
    "dates",
    "custom",
}
MAX_PROPOSAL = 8192
STATUS = "unverified_proposal"


class Access:
    @classmethod
    def configured(cls):
        return cls(
            os.getenv("ROLODEX_MCP_IDS", ""), os.getenv("ROLODEX_MCP_FIELDS", "")
        )

    def __init__(self, identifiers: str, fields: str):
        self.ids = sorted(set(identifiers.split(",")))
        self.fields = set(fields.split(","))
        require(1 <= len(self.ids) <= 25, "Allow 1 to 25 contact IDs")
        for identifier in self.ids:
            check_id(identifier)
        require(self.fields <= AVAILABLE, "Set an explicit list of supported fields")

    def _active(self, client, identifier):
        require(identifier in self.ids, "Unavailable contact")
        record = client.get(identifier)
        require(not record.data.get("archived", False), "Unavailable contact")
        return record

    def _project(self, record):
        return {key: value for key, value in record.data.items() if key in self.fields}

    def lookup(self, client, id):
        record = self._active(client, id)
        fields = self._project(record)
        require(len(json.dumps(fields)) <= 65536, "Narrow the approved fields")
        return {"id": id, "revision": record.revision, "fields": fields}

    def search(self, client, query):
        terms = query.casefold().split()
        matches = []
        for identifier in self.ids:
            record = client.get(identifier)
            if record.data.get("archived", False):
                continue
            fields = self._project(record)
            text = "\n".join(search_terms(fields)).casefold()
            if all(term in text for term in terms):
                summary = {"id": identifier, "revision": record.revision}
                if "name" in fields:
                    summary["name"] = fields["name"]
                matches.append(summary)
        return {"matches": matches}

    def check(self, client, proposal):
        require(
            proposal.keys() == {"status", "id", "revision", "changes"}
            and proposal["status"] == STATUS,
            "Expected an unverified proposal",
        )
        changes = proposal["changes"]
        require(
            isinstance(changes, dict) and changes and changes.keys() <= self.fields,
            "Unapproved changes",
        )
        require(len(json.dumps(proposal)) <= MAX_PROPOSAL, "Proposal too large")
        record = self._active(client, proposal["id"])
        if (
            type(proposal["revision"]) is not int
            or proposal["revision"] != record.revision
        ):
            raise Conflict()
        encode(record.data | changes)
        return record

    def propose(self, client, id, revision, changes):
        proposal = {
            "status": STATUS,
            "id": id,
            "revision": revision,
            "changes": changes,
        }
        self.check(client, proposal)
        return proposal


def confirm(record, changes):
    review = {
        "id": record.id,
        "name": record.data["name"],
        "revision": record.revision,
        "current": {key: record.data.get(key) for key in changes},
        "unverified_replacements": changes,
    }
    with (
        open("/dev/tty", "w", encoding="utf-8") as terminal,
        open("/dev/tty", encoding="utf-8") as keyboard,
    ):
        print(json.dumps(review, indent=2, ensure_ascii=True), file=terminal)
        print("Type APPLY to save these changes: ", end="", file=terminal, flush=True)
        return keyboard.readline() == "APPLY\n"


def main():
    try:
        raw = sys.stdin.buffer.read(MAX_PROPOSAL + 1)
        require(len(raw) <= MAX_PROPOSAL, "Proposal too large")
        proposal = parse_object(raw)
        client = Client.configured()
        record = Access.configured().check(client, proposal)
        require(confirm(record, proposal["changes"]), "Cancelled")
        saved = client.update(record.id, record.revision, proposal["changes"])
        print(f"Saved revision {saved.revision}")
        return 0
    except RolodexError as error:
        print(error, file=sys.stderr)
    except (OSError, KeyboardInterrupt):
        print("Review requires a local terminal", file=sys.stderr)
    return 1
