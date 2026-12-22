"""Contacts without file contents, remembered between reads.

Listing and searching need every contact but no photo or attachment. The service lists revisions,
so only contacts that changed are read again. With a path, the summaries also survive a restart,
sealed with the vault key.
"""

import base64
import json
import os
from dataclasses import dataclass
from pathlib import Path

from .images import InvalidPhoto, thumbnail
from .model import Record
from .sealing import Sealer, Tampered

MARKER = b"RDXS1"
MEDIA = ("photos", "attachments")


@dataclass(frozen=True)
class Summary:
    record: Record
    thumbnail: str = ""


def summarize(record: Record) -> Summary:
    data = dict(record.data)
    for key in MEDIA:
        if key in data:
            data[key] = [
                {"name": item["name"], "mime": item["mime"]} for item in data[key]
            ]
    small = ""
    if photos := record.data.get("photos"):
        first = photos[0]
        try:
            payload = thumbnail(base64.b64decode(first["data"]), first["mime"])
            small = base64.b64encode(payload).decode("ascii")
        except InvalidPhoto:
            # Another device saved a photo that this one cannot show. The contact still can.
            pass
    return Summary(Record(record.id, record.revision, data), small)


class Summaries:
    def __init__(self, sealer: Sealer, path: Path | None = None):
        self._sealer = sealer
        self._path = path
        self._entries = self._load()
        self._changed = False

    def get(self, identifier: str) -> Summary | None:
        return self._entries.get(identifier)

    def put(self, record: Record) -> Summary:
        summary = summarize(record)
        self._entries[record.id] = summary
        self._changed = True
        return summary

    def keep(self, identifiers):
        """Forget every contact the service no longer lists."""
        for identifier in self._entries.keys() - identifiers:
            self._entries.pop(identifier, None)
            self._changed = True

    def _load(self):
        if self._path is None:
            return {}
        try:
            sealed = self._path.read_bytes()
            if not sealed.startswith(MARKER):
                return {}
            body = self._sealer.open(sealed[len(MARKER) :], MARKER)
            return {
                identifier: Summary(Record(identifier, revision, data), small)
                for identifier, revision, data, small in json.loads(body)
            }
        except (OSError, Tampered, ValueError):
            # Everything here can be read from the service again.
            return {}

    def save(self):
        if self._path is None or not self._changed:
            return
        self._changed = False
        body = json.dumps(
            [
                [item.record.id, item.record.revision, item.record.data, item.thumbnail]
                for item in list(self._entries.values())
            ],
            ensure_ascii=False,
            separators=(",", ":"),
        ).encode()
        partial = self._path.with_suffix(".partial")
        try:
            with os.fdopen(
                os.open(partial, os.O_CREAT | os.O_TRUNC | os.O_WRONLY, 0o600), "wb"
            ) as output:
                output.write(MARKER + self._sealer.seal(body, MARKER))
            partial.replace(self._path)
        except OSError:
            self._changed = True
