"""Local duplicate suggestions. This module never writes to a vault."""

import re
from copy import deepcopy

from .model import encode, require


def digits(number):
    return re.sub(r"\D", "", number)


def signals(data):
    yield "Same Name", " ".join(data["name"].casefold().split())
    for number in data.get("numbers", []):
        normalized = digits(number)
        if len(normalized) >= 7:
            yield "Same Phone Number", normalized
    for label, address in data.get("custom", {}).items():
        if label.casefold() in {"email", "e-mail"} and "@" in address:
            yield "Same Email", address.strip().casefold()


def duplicates(records):
    """Compare active contacts against the first match per normalized value."""
    index = {}
    pairs = {}
    for record in records:
        if record.data.get("archived", False):
            continue
        for reason, value in signals(record.data):
            other = index.setdefault((reason, value), record.id)
            if other != record.id:
                pair = (other, record.id)
                pairs.setdefault(pair, set()).add(reason)
        if len(pairs) >= 100:
            break
        require(len(index) <= 100000, "Narrow the duplicate review")
    return [
        {"left": left, "right": right, "reasons": sorted(reasons)}
        for (left, right), reasons in list(pairs.items())[:100]
    ]


def merge_plan(primary, secondary):
    require(
        primary.id != secondary.id
        and not primary.data.get("archived")
        and not secondary.data.get("archived"),
        "Choose two different active contacts",
    )
    changes = {}
    conflicts = []
    for key, value in secondary.data.items():
        current = primary.data.get(key)
        if key in ("archived", "phone_sync") or current == value:
            continue
        if isinstance(value, list):
            combined = list(current or [])
            for item in value:
                if key == "relationships" and item.get("id") in (
                    primary.id,
                    secondary.id,
                ):
                    continue
                if key == "numbers" and any(
                    digits(item) == digits(existing) for existing in combined
                ):
                    continue
                if item not in combined:
                    combined.append(item)
            if combined and combined != current:
                changes[key] = combined
        elif isinstance(value, dict):
            combined = value | (current or {})
            if combined != current:
                changes[key] = combined
            for label, content in value.items():
                if label in (current or {}) and current[label] != content:
                    conflicts.append(f"{key}.{label}")
        elif current is None:
            changes[key] = value
        else:
            conflicts.append(key)
    encode(primary.data | changes)
    return {"changes": deepcopy(changes), "conflicts": conflicts}
