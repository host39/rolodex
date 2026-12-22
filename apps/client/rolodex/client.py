"""Trusted single-owner client. Only an opaque envelope crosses the wire."""

import hashlib
import os
import re
import stat
import threading
from base64 import b64decode
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from http.client import HTTPConnection, HTTPException, HTTPSConnection
from pathlib import Path
from uuid import uuid4

from .filters import Filters
from .model import (
    MAX_BYTES,
    OPTIONAL_FIELDS,
    Record,
    RolodexError,
    check_id,
    check_photos,
    encode,
    parse_object,
    parse_url,
    require,
    validate,
)
from .sealing import Sealer, Tampered
from .summaries import Summaries, summarize

VERSION = b"RDX1"
# The service answers eight requests at once, and other clients need some of them.
PARALLEL_READS = 4
VAULT_ID = "00000000-0000-0000-0000-000000000000"
VAULT_CHECK = {"name": "Rolodex vault key check"}


class Conflict(RolodexError):
    def __init__(self):
        super().__init__("Stale revision. Review the current record before retrying.")


class NotFound(RolodexError):
    pass


def key_path():
    return Path(
        os.environ.get("ROLODEX_KEY_FILE", "~/.config/rolodex/key")
    ).expanduser()


def initialize():
    path = key_path()
    try:
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with os.fdopen(
            os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb"
        ) as output:
            output.write(os.urandom(32))
            output.flush()
            os.fsync(output.fileno())
    except FileExistsError:
        raise RolodexError("Key already exists. Refusing to overwrite it.") from None
    except OSError:
        raise RolodexError("Could not create the local key") from None


def read_key():
    try:
        with os.fdopen(
            os.open(key_path(), os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb"
        ) as source:
            info = os.fstat(source.fileno())
            require(
                stat.S_ISREG(info.st_mode)
                and info.st_uid == os.getuid()
                and not info.st_mode & 0o077,
                "Key file must be private and owned by this user",
            )
            return source.read(33)
    except OSError:
        raise RolodexError(
            "Cannot read the local key. Restore your backup or run init for a new vault."
        ) from None


def associated(identifier, revision):
    return VERSION + identifier.encode("ascii") + revision.to_bytes(8, "big")


class Client:
    @classmethod
    def configured(cls):
        return cls(
            os.getenv("ROLODEX_URL", ""), os.getenv("ROLODEX_TOKEN", ""), read_key()
        )

    def __init__(self, url: str, token: str, key: bytes, summaries: Path | None = None):
        parts = parse_url(url)
        require(
            parts.path in ("", "/") and not parts.query and not parts.fragment,
            "Use the service address without a path",
        )
        require(
            parts.scheme == "https"
            or (
                parts.scheme == "http"
                and parts.hostname in ("127.0.0.1", "::1", "localhost")
            ),
            "Use HTTPS or local loopback HTTP",
        )
        require(
            isinstance(token, str) and re.fullmatch(r"[!-~]{1,4096}", token),
            "Set the service token",
        )
        require(isinstance(key, bytes) and len(key) == 32, "Expected a 32-byte key")
        self.url = url.rstrip("/")
        self.key_id = hashlib.sha256(key).hexdigest()
        self._parts = parts
        self._token = token
        self._sealer = Sealer(key)
        self._summaries = Summaries(self._sealer, summaries)
        self._reading = threading.Lock()

    def _request(
        self, suffix, payload=None, expected=None, limit=MAX_BYTES, method="GET"
    ):
        headers = {"Authorization": "Bearer " + self._token}
        if expected is not None:
            headers["If-Match"] = f'"{expected}"'
        if payload is not None:
            headers["Content-Type"] = "application/octet-stream"
        transport = HTTPSConnection if self._parts.scheme == "https" else HTTPConnection
        connection = transport(self._parts.hostname, self._parts.port, timeout=20)
        try:
            connection.request(
                method,
                "/v1/records" + suffix,
                payload,
                headers,
            )
            with connection.getresponse() as response:
                if response.status == 412:
                    raise Conflict()
                if response.status == 404:
                    raise NotFound("Record not found")
                require(
                    response.status == (200 if method == "GET" else 204),
                    f"Service returned HTTP {response.status}",
                )
                body = response.read(limit + 1)
                require(len(body) <= limit, "Oversized response")
                return response.getheader("ETag"), body
        except (HTTPException, OSError, ValueError):
            raise RolodexError("Cannot communicate with Rolodex") from None
        finally:
            connection.close()

    def get(self, identifier: str) -> Record:
        require(identifier != VAULT_ID, "Reserved record ID")
        return self._read(identifier)

    def _read(self, identifier):
        check_id(identifier)
        tag, envelope = self._request("/" + identifier)
        require(tag and re.fullmatch(r'"[1-9][0-9]{0,18}"', tag), "Invalid revision")
        revision = int(tag[1:-1])
        require(
            envelope.startswith(VERSION) and len(envelope) >= 32,
            "Invalid encrypted record",
        )
        try:
            body = self._sealer.open(envelope[4:], associated(identifier, revision))
        except Tampered:
            raise RolodexError(
                "Record authentication failed. Check the local key and service."
            ) from None
        data = parse_object(body)
        validate(data)
        return Record(identifier, revision, data)

    def _save(self, identifier, expected, data):
        body = encode(data)
        revision = expected + 1
        envelope = VERSION + self._sealer.seal(body, associated(identifier, revision))
        tag, _ = self._request("/" + identifier, envelope, expected, method="PUT")
        require(
            tag == f'"{revision}"', "Unexpected revision after write. Check the record."
        )
        record = Record(identifier, revision, data)
        if identifier != VAULT_ID:
            self._summaries.put(record)
        return record

    def check_key(self):
        """Prove that this key opens the vault. The first use of a new vault stores the proof."""
        try:
            check = self._read(VAULT_ID)
        except NotFound:
            try:
                self._save(VAULT_ID, 0, VAULT_CHECK)
                return
            except Conflict:
                check = self._read(VAULT_ID)
        require(
            check.revision == 1 and check.data == VAULT_CHECK, "Invalid vault key check"
        )

    def _check_links(self, identifier, links):
        for link in links:
            if "id" in link:
                require(link["id"] != identifier, "Cannot link a record to itself")
                self.get(link["id"])

    def create(self, data: dict) -> Record:
        validate(data)
        check_photos(data.get("photos", []))
        self.check_key()
        identifier = str(uuid4())
        self._check_links(identifier, data.get("relationships", []))
        return self._save(identifier, 0, data)

    def update(self, identifier: str, revision: int, changes: dict) -> Record:
        require(type(revision) is int and revision > 0, "Expected a positive revision")
        require(isinstance(changes, dict) and changes, "Expected changed fields")
        record = self.get(identifier)
        if record.revision != revision:
            raise Conflict()
        data = record.data | changes
        for key, value in changes.items():
            if value is None and key in OPTIONAL_FIELDS:
                data.pop(key, None)
        if "archived" in changes and "archived_on" not in changes:
            data.pop("archived_on", None)
            if data.get("archived"):
                data["archived_on"] = (
                    record.data.get("archived_on") or date.today().isoformat()
                )
        validate(data)
        known = record.data.get("photos", [])
        check_photos([photo for photo in data.get("photos", []) if photo not in known])
        # A saved link can outlive its target, so only new links need one.
        saved = record.data.get("relationships", [])
        self._check_links(
            identifier,
            [link for link in data.get("relationships", []) if link not in saved],
        )
        return self._save(identifier, revision, data)

    def delete(self, identifier: str, revision: int):
        """Remove an archived record for good. The service keeps no copy."""
        require(type(revision) is int and revision > 0, "Expected a positive revision")
        record = self.get(identifier)
        if record.revision != revision:
            raise Conflict()
        require(
            record.data.get("archived", False), "Archive the contact before deleting it"
        )
        self._request("/" + identifier, expected=revision, method="DELETE")

    def links(self, identifier: str) -> list[dict]:
        return self.resolve(self.get(identifier).data.get("relationships", []))

    def resolve(self, links: list[dict]) -> list[dict]:
        """Add the current name to each link that points at a record."""
        resolved = []
        for link in links:
            if "id" in link:
                try:
                    link = {**link, "name": self.get(link["id"]).data["name"]}
                except NotFound:
                    link = {**link, "missing": True}
            resolved.append(link)
        return resolved

    def _versions(self):
        """Stream the ID and revision of every record, one page at a time."""
        after = ""
        while True:
            suffix = "?after=" + after if after else ""
            _, body = self._request(suffix, limit=8192)
            page = parse_object(body)
            require(
                page.keys() == {"records"}
                and isinstance(page["records"], list)
                and len(page["records"]) <= 100
                and all(
                    isinstance(entry, dict)
                    and entry.keys() == {"id", "revision"}
                    and type(entry["revision"]) is int
                    for entry in page["records"]
                ),
                "Invalid record page",
            )
            if not page["records"]:
                return
            for entry in page["records"]:
                identifier = entry["id"]
                check_id(identifier)
                require(identifier > after, "Unordered record page")
                after = identifier
                if identifier != VAULT_ID:
                    yield identifier, entry["revision"]

    def records(self):
        """Stream all records with their files, including archived entries."""
        for identifier, _ in self._versions():
            try:
                record = self.get(identifier)
            except NotFound:
                # Deleted since the page was listed.
                continue
            yield record

    def summaries(self) -> list[Record]:
        """All records without file contents. Reads only what changed since the last call."""

        def read(identifier):
            try:
                self._summaries.put(self.get(identifier))
            except NotFound:
                return

        with self._reading:
            versions = dict(self._versions())
            self._summaries.keep(versions.keys())
            changed = [
                identifier
                for identifier, revision in versions.items()
                if not (known := self._summaries.get(identifier))
                or known.record.revision != revision
            ]
            try:
                with ThreadPoolExecutor(PARALLEL_READS) as pool:
                    for _ in pool.map(read, changed):
                        pass
            finally:
                # An interrupted first read continues where it stopped.
                self._summaries.save()
            return [
                known.record
                for identifier in versions
                if (known := self._summaries.get(identifier))
            ]

    def thumbnail(self, identifier: str) -> bytes | None:
        """A small JPEG of the contact's first photo."""
        known = self._summaries.get(identifier) or summarize(self.get(identifier))
        return b64decode(known.thumbnail) if known.thumbnail else None

    def search(
        self,
        query: str = "",
        *,
        archived: bool = False,
        filters: dict | None = None,
        upcoming_days: int = 30,
    ):
        """Matching records, without the contents of their photos and attachments."""
        require(
            isinstance(query, str) and len(query) <= 512 and type(archived) is bool,
            "Invalid search",
        )
        selected = Filters(filters, upcoming_days)
        terms = query.casefold().split()
        for record in self.summaries():
            if record.data.get("archived", False) != archived or not selected.matches(
                record.data
            ):
                continue
            if not terms:
                yield record
                continue
            text = "\n".join(search_terms(record.data)).casefold()
            if all(term in text for term in terms):
                yield record


def search_terms(data):
    for key, value in data.items():
        if isinstance(value, str):
            yield value
        elif isinstance(value, dict):
            yield from value.keys()
            yield from value.values()
        elif key in ("photos", "attachments"):
            yield from (item["name"] for item in value)
        elif key == "relationships":
            for link in value:
                yield from link.values()
        elif isinstance(value, list):
            yield from value
            if key == "numbers":
                yield from (re.sub(r"\D", "", number) for number in value)
