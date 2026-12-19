"""Read a bounded subset of local CSV and vCard fields without resolving URIs."""

import csv
import io
import re

from .model import RolodexError, require

COLUMNS = {
    "name": "name",
    "full name": "name",
    "display name": "name",
    "first name": "first",
    "given name": "first",
    "last name": "last",
    "family name": "last",
    "organization": "employer",
    "company": "employer",
    "employer": "employer",
    "organization name": "employer",
    "organization 1 name": "employer",
    "work": "work",
    "job title": "work",
    "title": "work",
    "organization title": "work",
    "organization 1 title": "work",
    "phone": "phone",
    "phone number": "phone",
    "mobile phone": "phone",
    "mobile": "phone",
    "home phone": "phone",
    "business phone": "phone",
    "work phone": "phone",
    "email": "email",
    "e mail": "email",
    "email address": "email",
    "e mail address": "email",
    "city": "city",
    "home city": "city",
    "work city": "city",
    "birthday": "birthday",
    "where met": "met",
    "met": "met",
}
VCARD_FIELDS = {
    "FN": "name",
    "ORG": "employer",
    "TITLE": "work",
    "TEL": "phone",
    "EMAIL": "email",
    "BDAY": "birthday",
}


def column(label):
    key = re.sub(r"[^a-z0-9]+", " ", label.casefold()).strip()
    if re.fullmatch(r"phone [0-9]+ value", key):
        return "phone"
    if re.fullmatch(r"e ?mail [0-9]+ value", key):
        return "email"
    return COLUMNS.get(key)


def contact_fields(pairs):
    data = {}
    for key, value in pairs:
        value = value.strip()
        if key is None or not value:
            continue
        if key == "phone":
            number = re.sub(r"^tel:", "", value, flags=re.IGNORECASE)
            numbers = data.setdefault("numbers", [])
            if number not in numbers:
                numbers.append(number)
            require(len(numbers) <= 100, "Too many phone numbers")
        elif key in ("email", "city"):
            data.setdefault("custom", {}).setdefault(key.title(), value)
        elif key == "birthday":
            if re.fullmatch(r"[0-9]{8}", value):
                value = f"{value[:4]}-{value[4:6]}-{value[6:]}"
            data.setdefault("dates", {}).setdefault("Birthday", value)
        else:
            data.setdefault(key, value)
    pieces = [data.pop(key, "") for key in ("first", "last")]
    data.setdefault("name", " ".join(pieces).strip())
    return data


def read_csv(text):
    rows = csv.reader(io.StringIO(text, newline=""), strict=True)
    try:
        labels = next(rows, [])
        require(1 <= len(labels) <= 100, "Expected CSV column headings")
        keys = [column(label) for label in labels]
        require(
            any(key in ("first", "last", "name") for key in keys),
            "CSV needs a name column",
        )
        for row in rows:
            if row:
                require(len(row) == len(keys), "Unexpected CSV column count")
                yield contact_fields(zip(keys, row, strict=True))
    except csv.Error:
        raise RolodexError("Invalid CSV") from None


def read_vcards(text):
    card = None
    version = None
    unfolded = re.sub(r"\r?\n[ \t]", "", text)
    for line in io.StringIO(unfolded, newline=None):
        line = line.rstrip("\n")
        if not line:
            continue
        if line.upper() == "BEGIN:VCARD":
            require(card is None, "Nested vCard")
            card = []
            version = None
            continue
        require(card is not None, "Expected a vCard")
        if line.upper() == "END:VCARD":
            require(version in ("3.0", "4.0"), "Expected vCard 3.0 or 4.0")
            yield contact_fields(card)
            card = None
            continue
        header, separator, value = line.partition(":")
        require(separator and len(header) <= 1024, "Invalid vCard field")
        key = header.split(";", 1)[0].split(".")[-1].upper()
        if key == "VERSION":
            require(version is None, "Repeated vCard version")
            version = value
        elif key in VCARD_FIELDS:
            require(
                "ENCODING=" not in header.upper(), "Encoded vCard field is unsupported"
            )
            require(len(card) < 200, "Too many vCard fields")
            if key == "ORG":
                value = value.split(";", 1)[0]
            value = re.sub(r"\\([,;\\])", r"\1", value)
            card.append((VCARD_FIELDS[key], value))
    require(card is None, "Unclosed vCard")
