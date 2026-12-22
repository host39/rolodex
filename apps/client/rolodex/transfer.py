"""Owner-confirmed plaintext exchange. Never write before validating the full batch."""

import hashlib
import io
import json

from .client import VAULT_ID
from .interchange import read_csv, read_vcards
from .model import (
    MAX_BYTES,
    Record,
    RolodexError,
    check_id,
    check_photos,
    encode,
    parse_object,
    require,
    validate,
)

MAX_CONTACTS = 1000
MAX_TEXT = 2 * 1024 * 1024


def check_links(contacts):
    identifiers = {identifier for identifier, _ in contacts if identifier}
    for identifier, data in contacts:
        for link in data.get("relationships", []):
            if "id" in link:
                require(
                    link["id"] != identifier and link["id"] in identifiers,
                    "Include every linked contact in the file",
                )


def export_json(records, *, confirmed=False):
    require(confirmed is True, "Confirm plaintext export")
    output = io.BytesIO()
    output.write(b'{"contacts":[')
    links = []
    seen = set()
    for record in records:
        require(len(seen) < MAX_CONTACTS, "Export exceeds 1000 contacts")
        check_id(record.id)
        require(
            record.id not in seen and record.id != VAULT_ID, "Invalid or repeated ID"
        )
        if seen:
            output.write(b",")
        seen.add(record.id)
        links.append(
            (record.id, {"relationships": record.data.get("relationships", [])})
        )
        validate(record.data)
        entry = json.dumps(
            {"id": record.id, **record.data}, ensure_ascii=False, separators=(",", ":")
        ).encode()
        require(output.tell() + len(entry) + 2 <= MAX_BYTES, "Export exceeds 16 MiB")
        output.write(entry)
    require(seen, "Choose at least one contact")
    check_links(links)
    output.write(b"]}")
    return output.getvalue().decode()


def select(client, identifiers=None, *, archived=None):
    """Read the chosen contacts, or all of them. A link leaving the file keeps only the name."""
    people = {record.id: record.data for record in client.summaries()}
    if identifiers is None:
        chosen = {
            identifier
            for identifier, data in people.items()
            if archived is None or data.get("archived", False) == archived
        }
    else:
        require(
            isinstance(identifiers, list)
            and 1 <= len(identifiers) <= MAX_CONTACTS
            and all(isinstance(identifier, str) for identifier in identifiers),
            "Choose 1 to 1000 contacts",
        )
        chosen = set(identifiers)
    for identifier in sorted(chosen):
        record = client.get(identifier)
        links = []
        for link in record.data.get("relationships", []):
            target = link.get("id")
            if target is None or target in chosen:
                links.append(link)
            elif target in people:
                links.append({"type": link["type"], "name": people[target]["name"]})
        yield Record(record.id, record.revision, record.data | {"relationships": links})


def parse_batch(text):
    require(
        isinstance(text, str) and 0 < len(text) <= MAX_BYTES,
        "Choose a file of at most 16 MiB",
    )
    try:
        raw = text.encode()
    except UnicodeError:
        raise RolodexError("Expected UTF-8 text") from None
    require(len(raw) <= MAX_BYTES, "File exceeds 16 MiB")
    digest = hashlib.sha256(raw).hexdigest()
    text = text.removeprefix("\ufeff").strip()
    warnings = []
    if text.startswith("{"):
        document = parse_object(text.encode())
        require(
            document.keys() == {"contacts"} and isinstance(document["contacts"], list),
            "Expected JSON with a contacts list",
        )
        source = document["contacts"]
        kind = "JSON"
    else:
        require(len(raw) <= MAX_TEXT, "CSV and vCard files must fit in 2 MiB")
        if text[:11].upper() == "BEGIN:VCARD":
            source = read_vcards(text)
            kind = "vCard"
        else:
            source = read_csv(text)
            kind = "CSV"
        warnings.append(
            "Only supported contact fields are imported. Review the file before continuing."
        )
    seen = set()
    contacts = []
    total = 0
    for row in source:
        require(len(contacts) < MAX_CONTACTS, "Import exceeds 1000 contacts")
        require(isinstance(row, dict), "Expected a contact object")
        identifier = None
        if "id" in row:
            identifier = row.pop("id")
            check_id(identifier)
            require(
                identifier not in seen and identifier != VAULT_ID,
                "Invalid or repeated ID",
            )
            seen.add(identifier)
        total += len(encode(row))
        check_photos(row.get("photos", []))
        require(total <= MAX_BYTES, "Total contact data exceeds 16 MiB")
        if row.pop("phone_sync", False) and "Phone sync will be off." not in warnings:
            warnings.append("Phone sync will be off.")
        contacts.append((identifier, row))
    require(contacts, "No contacts found")
    check_links(contacts)
    return contacts, {
        "count": len(contacts),
        "names": [data["name"] for _, data in contacts],
        "format": kind,
        "warnings": warnings,
        "digest": digest,
    }


def preview_import(text):
    return parse_batch(text)[1]


def apply_import(client, text, digest, *, confirmed=False):
    require(confirmed is True, "Confirm import")
    contacts, preview = parse_batch(text)
    require(digest == preview["digest"], "File changed. Preview it again.")
    created = []
    replacements = {}
    pending = []
    try:
        # Allocate new IDs first so reciprocal links can be rebuilt safely.
        for identifier, data in contacts:
            links = data.get("relationships", [])
            internal = any("id" in link for link in links)
            if internal:
                data["relationships"] = [link for link in links if "id" not in link]
            record = client.create(data)
            created.append(record.id)
            if identifier:
                replacements[identifier] = record.id
            if internal:
                pending.append((record.id, record.revision, links))
        for identifier, revision, links in pending:
            for link in links:
                if "id" in link:
                    link["id"] = replacements[link["id"]]
            client.update(identifier, revision, {"relationships": links})
    except RolodexError:
        raise RolodexError(
            f"Import interrupted. {len(created)} of {len(contacts)} creations confirmed. Records or links may be incomplete. Review saved contacts before another import."
        ) from None
    return created
