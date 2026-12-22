"""Validate contact JSON at both ends of local serialization."""

import base64
import io
import json
import re
from dataclasses import dataclass, field
from datetime import date
from urllib.parse import urlsplit
from uuid import UUID

from PIL import Image

MAX_BYTES = 16 * 1024 * 1024
MAX_JSON = MAX_BYTES - 32  # Version, nonce and authentication tag
OPTIONAL_FIELDS = {
    "work",
    "employer",
    "met",
    "notes",
    "phone_sync",
    "starred",
    "archived",
    "archived_on",
    "dates",
    "custom",
    "numbers",
    "profiles",
    "likes",
    "dislikes",
    "tags",
    "relationships",
    "photos",
    "attachments",
}
PHOTO_FORMATS = {"image/jpeg": "JPEG", "image/png": "PNG", "image/webp": "WEBP"}


class RolodexError(Exception):
    """Failure with a message safe for the local CLI."""


@dataclass(frozen=True)
class Record:
    id: str
    revision: int
    data: dict = field(repr=False)


def require(condition, message="Invalid contact field"):
    if not condition:
        raise RolodexError(message)


def check_id(identifier):
    try:
        require(
            isinstance(identifier, str) and str(UUID(identifier)) == identifier,
            "Invalid record ID",
        )
    except ValueError:
        raise RolodexError("Invalid record ID") from None


def check_text(text, limit=512, multiline=False):
    require(isinstance(text, str) and 0 < len(text) <= limit and text.strip())
    require(
        all(char.isprintable() or (multiline and char in "\r\n\t") for char in text)
    )


def parse_url(url):
    try:
        check_text(url, 2048)
        require(not any(char.isspace() or char == "\\" for char in url))
        parts = urlsplit(url)
        require(
            parts.hostname and parts.username is None and parts.port != 0, "Invalid URL"
        )
        return parts
    except ValueError:
        raise RolodexError("Invalid URL") from None


def check_media(item, photo):
    require(isinstance(item, dict) and item.keys() == {"name", "mime", "data"})
    name, mime, encoded = item["name"], item["mime"], item["data"]
    check_text(name, 255)
    require(name not in {".", ".."} and not any(char in name for char in "/\\"))
    check_text(mime, 128)
    require(re.fullmatch(r"[\w.+-]+/[\w.+-]+", mime, re.ASCII))
    require(isinstance(encoded, str) and 0 < len(encoded) <= MAX_JSON)
    try:
        payload = base64.b64decode(encoded, validate=True)
    except ValueError:
        raise RolodexError("Invalid base64") from None
    if photo:
        require(mime in PHOTO_FORMATS, "Unsupported photo type")
        try:
            with Image.open(
                io.BytesIO(payload), formats=[PHOTO_FORMATS[mime]]
            ) as image:
                require(
                    image.width * image.height <= 40_000_000
                    and not getattr(image, "is_animated", False),
                    "Invalid photo dimensions or animation",
                )
                image.load()
        except (
            ValueError,
            OSError,
            SyntaxError,
            Image.DecompressionBombError,
            OverflowError,
        ):
            raise RolodexError("Invalid photo") from None


def check_date(text):
    try:
        require(date.fromisoformat(text).isoformat() == text)
    except (TypeError, ValueError):
        raise RolodexError("Expected a calendar date YYYY-MM-DD") from None


def check_list(key, items):
    require(
        isinstance(items, list)
        and len(items) <= (10 if key in ("photos", "attachments") else 100)
    )
    for item in items:
        if key == "relationships":
            require(
                isinstance(item, dict)
                and item.keys() in ({"type", "id"}, {"type", "name"})
            )
            check_text(item["type"])
            if "id" in item:
                check_id(item["id"])
            else:
                check_text(item["name"])
        elif key in ("photos", "attachments"):
            check_media(item, key == "photos")
        elif key == "profiles":
            require(parse_url(item).scheme == "https", "Profiles require HTTPS")
        elif key == "numbers":
            check_text(item, 64)
            require(
                re.fullmatch(r"\+?[0-9(). -]+", item)
                and any(char.isdigit() for char in item),
                "Invalid phone number",
            )
        else:
            check_text(item)


def validate(data: dict):
    require(isinstance(data, dict) and "name" in data, "A contact needs a name")
    for key, value in data.items():
        if key in ("name", "work", "employer", "met"):
            check_text(value)
        elif key == "notes":
            check_text(value, 65536, multiline=True)
        elif key == "archived_on":
            check_date(value)
        elif key in ("phone_sync", "archived", "starred"):
            require(type(value) is bool, "Expected a boolean flag")
        elif key in ("dates", "custom"):
            require(isinstance(value, dict) and len(value) <= 100)
            for label, content in value.items():
                check_text(label)
                check_text(content, 4096)
                if key == "dates":
                    check_date(content)
        elif key in (
            "numbers",
            "profiles",
            "likes",
            "dislikes",
            "tags",
            "relationships",
            "photos",
            "attachments",
        ):
            check_list(key, value)
        else:
            raise RolodexError("Unknown contact field")


def encode(data):
    validate(data)
    body = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode()
    require(len(body) <= MAX_JSON, "Encrypted record exceeds 16 MiB")
    return body


def unique_fields(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "Duplicate JSON field")
    return result


def parse_object(body):
    try:
        data = json.loads(body.decode(), object_pairs_hook=unique_fields)
    except (ValueError, RecursionError):
        raise RolodexError("Invalid JSON") from None
    require(isinstance(data, dict), "Expected a JSON object")
    return data
