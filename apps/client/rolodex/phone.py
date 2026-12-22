"""Project opted-in records into a dedicated, one-way CardDAV address book."""

import argparse
import base64
import hashlib
import http.client
import io
import json
import os
import re
import sqlite3
import stat
import sys
from collections.abc import Iterable
from contextlib import closing
from pathlib import Path
from uuid import UUID

from PIL import Image

from . import Client, Record, RolodexError
from .images import InvalidPhoto, check, upright
from .model import parse_url

MAX_CARD = 2 * 1024 * 1024


def _photo(photos):
    best = None
    for item in photos:
        payload = base64.b64decode(item["data"])
        try:
            check(payload, item["mime"])
        except InvalidPhoto:
            # The Android app reads some photos that this computer cannot.
            continue
        with Image.open(io.BytesIO(payload), formats=("JPEG", "PNG", "WEBP")) as image:
            if best is None or min(image.size) > min(best.size):
                best = upright(image).convert("RGB")
    if best is None:
        return None
    best.thumbnail((720, 720), Image.Resampling.LANCZOS)
    # Copy only the pixels to discard EXIF, location, profiles and comments.
    clean = Image.new("RGB", best.size)
    clean.paste(best)
    output = io.BytesIO()
    clean.save(output, format="JPEG", quality=90)
    return base64.b64encode(output.getvalue()).decode("ascii")


def _fold(line):
    content = line.encode()
    start = 0
    while start < len(content):
        prefix = b" " if start else b""
        end = min(start + 75 - len(prefix), len(content))
        while end < len(content) and content[end] & 0xC0 == 0x80:
            end -= 1
        yield prefix + content[start:end]
        start = end


def _card(uid, person):
    name = " ".join(person["name"].splitlines()).strip()
    name = re.sub(r"([\\,;])", r"\\\1", name)
    lines = ["BEGIN:VCARD", "VERSION:3.0", f"UID:{uid}", f"FN:{name}", f"N:{name};;;;"]
    photo = _photo(person.get("photos", []))
    if photo:
        lines.append("PHOTO;ENCODING=b;TYPE=JPEG:" + photo)
    for number in person["numbers"]:
        if not re.fullmatch(r"[+0-9 ()*#.,-]+", number):
            raise RolodexError("Use dialable numbers for phone sync.")
        lines.append("TEL:" + number)
    lines.append("END:VCARD")
    result = b"\r\n".join(part for line in lines for part in _fold(line)) + b"\r\n"
    if len(result) > MAX_CARD:
        raise RolodexError("Phone contact exceeds the size limit.")
    return result


def _digest(card):
    # Servers can refold lines without changing the vCard.
    return hashlib.sha256(card.replace(b"\r\n ", b"")).digest()


class _Book:
    def __init__(self, source):
        address = os.getenv("ROLODEX_CARDDAV_URL", "")
        user = os.getenv("ROLODEX_CARDDAV_USER", "")
        password = os.getenv("ROLODEX_CARDDAV_PASSWORD", "")
        url = parse_url(address)
        host, port = url.hostname, url.port
        local = url.scheme == "http" and host in {"127.0.0.1", "::1"}
        if (
            not host
            or (url.scheme != "https" and not local)
            or url.username is not None
            or url.query
            or url.fragment
            or not re.fullmatch(r"(?:/[A-Za-z0-9_-][A-Za-z0-9_.-]*){2,}/?", url.path)
            or not user
            or ":" in user
            or not password
        ):
            raise RolodexError(
                "Configure a private HTTPS CardDAV book URL, user and password."
            )
        connection = (
            http.client.HTTPConnection if local else http.client.HTTPSConnection
        )
        self.connection = connection(host, port, timeout=15)
        self.path = url.path.rstrip("/") + "/"
        self.authorization = (
            "Basic " + base64.b64encode(f"{user}:{password}".encode()).decode()
        )
        self.identity = hashlib.sha256(
            json.dumps([source, address.rstrip("/"), user]).encode()
        ).digest()

    def request(self, method, uid, body=None, **headers):
        headers["Authorization"] = self.authorization
        if body is not None:
            headers["Content-Type"] = "text/vcard; charset=utf-8"
        try:
            self.connection.request(method, self.path + uid + ".vcf", body, headers)
            with self.connection.getresponse() as response:
                if response.status in {409, 412}:
                    raise _Conflict()
                if response.status == 404 and method in {"GET", "DELETE"}:
                    return None, None
                expected = {"GET": (200,), "PUT": (201, 204), "DELETE": (200, 204)}
                if response.status not in expected[method]:
                    raise RolodexError(f"CardDAV returned HTTP {response.status}.")
                if method == "GET":
                    etag = response.getheader("ETag", "")
                    card = response.read(MAX_CARD + 1)
                    if len(card) > MAX_CARD or not re.fullmatch(r'"[!#-~]+"', etag):
                        raise _Conflict()
                    return _digest(card), etag
        finally:
            self.connection.close()


class _Conflict(Exception):
    pass


def _uid(book, identifier):
    return str(
        UUID(
            bytes=hashlib.sha256(book.identity + identifier.encode()).digest()[:16],
            version=4,
        )
    )


def _remove(database, book, uid, etag):
    if etag:
        book.request("DELETE", uid, **{"If-Match": etag})
    database.execute("DELETE FROM cards WHERE uid=?", (uid,))
    database.commit()
    return "removed"


def _prune(database, book, seen):
    """Take cards off the phone when their contact was deleted from the vault."""
    conflicts = removed = 0
    for uid, previous, pending in database.execute(
        "SELECT uid, previous, pending FROM cards"
    ).fetchall():
        if uid in seen:
            continue
        try:
            current, etag = book.request("GET", uid)
            if current and current not in (previous, pending):
                raise _Conflict()
            _remove(database, book, uid, etag)
            removed += 1
        except _Conflict:
            conflicts += 1
    return removed, conflicts


def _apply(database, book, record):
    person = record.data
    selected = (
        person.get("phone_sync") is True
        and person.get("archived", False) is False
        and bool(person.get("numbers"))
    )
    uid = _uid(book, record.id)
    entry = database.execute(
        "SELECT previous, pending FROM cards WHERE uid=?", (uid,)
    ).fetchone()
    if not selected and not entry:
        return None
    current, etag = book.request("GET", uid)
    if current and (not entry or current not in entry):
        raise _Conflict()
    if not selected:
        return _remove(database, book, uid, etag)

    card = _card(uid, person)
    desired = _digest(card)
    if entry == (desired, None) and desired == current:
        return "unchanged"
    if desired != current:
        # Persist both possible outcomes before crossing the network boundary.
        database.execute(
            "INSERT OR REPLACE INTO cards VALUES (?,?,?)", (uid, current, desired)
        )
        database.commit()
        guard = {"If-Match": etag} if current else {"If-None-Match": "*"}
        book.request("PUT", uid, card, **guard)
    database.execute("INSERT OR REPLACE INTO cards VALUES (?,?,NULL)", (uid, desired))
    database.commit()
    return "updated" if desired != current else "unchanged"


def sync(records: Iterable[Record], state_dir: Path, *, source: str):
    book = _Book(source)
    state_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    info = state_dir.lstat()
    if (
        not stat.S_ISDIR(info.st_mode)
        or info.st_uid != os.getuid()
        or info.st_mode & 0o077
    ):
        raise RolodexError(
            "Phone state directory must be private and owned by this user."
        )
    counts = {"updated": 0, "removed": 0, "unchanged": 0}
    conflicts = 0
    with closing(sqlite3.connect(state_dir / "phone.sqlite", timeout=0)) as database:
        # Keep an exclusive lock across commits so two syncs cannot interleave.
        database.execute("PRAGMA locking_mode=EXCLUSIVE")
        database.execute("BEGIN EXCLUSIVE")
        database.execute("CREATE TABLE IF NOT EXISTS book (identity BLOB NOT NULL)")
        database.execute(
            "CREATE TABLE IF NOT EXISTS cards (uid TEXT PRIMARY KEY, previous BLOB, pending BLOB)"
        )
        bound = database.execute("SELECT identity FROM book").fetchone()
        if not bound:
            database.execute("INSERT INTO book VALUES (?)", (book.identity,))
        elif bound[0] != book.identity:
            raise RolodexError(
                "Phone state belongs to a different source or CardDAV book."
            )
        database.commit()
        seen = set()
        for record in records:
            seen.add(_uid(book, record.id))
            try:
                result = _apply(database, book, record)
                if result:
                    counts[result] += 1
            except _Conflict:
                conflicts += 1
        # An empty vault more likely means a wrong or restored server than a full deletion.
        removed, stale = _prune(database, book, seen) if seen else (0, 0)
        counts["removed"] += removed
        conflicts += stale
    if conflicts:
        raise RolodexError(
            f"{conflicts} CardDAV conflict(s). Review the book before retrying."
        )
    return counts


def main(argv=None):
    argparse.ArgumentParser(
        description="Sync selected contacts to a private CardDAV book."
    ).parse_args(argv)
    try:
        client = Client.configured()
        state = (
            Path(os.getenv("XDG_STATE_HOME") or Path.home() / ".local/state")
            / "rolodex"
        )
        counts = sync(client.records(), state, source=f"{client.url}|{client.key_id}")
        print(json.dumps(counts))
        return 0
    except RolodexError as error:
        print(error, file=sys.stderr)
    except (
        OSError,
        ValueError,
        http.client.HTTPException,
        sqlite3.Error,
        Image.DecompressionBombError,
    ):
        print(
            "Phone sync incomplete. Check connection, photos and local state before retrying.",
            file=sys.stderr,
        )
    return 1
