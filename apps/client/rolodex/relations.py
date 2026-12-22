"""Read stored links from both sides. A link stored on Ana as type T and pointing at Ben
says that Ben is Ana's T."""

PAIRS = [
    ("Spouse", "Spouse"),
    ("Partner", "Partner"),
    ("Parent", "Child"),
    ("Sibling", "Sibling"),
    ("Friend", "Friend"),
    ("Manager", "Report"),
    ("Introduced By", "Introduced"),
]
INVERSE = {
    first.casefold(): second
    for pair in PAIRS
    for first, second in (pair, reversed(pair))
}


def inverse(kind):
    return INVERSE.get(kind.strip().casefold())


def describe(role, name):
    """Say what someone is to a named person, given their role for that person."""
    key = role.strip().casefold()
    if key == "introduced":
        return f"Introduced by {name}"
    if key == "introduced by":
        return f"Introduced {name}"
    return f"{role} of {name}"


def connect(records):
    """List each contact's links, including those stored on the other contact.

    `type` is what the other person is to this contact, `label` what this contact is to them.
    `owner`, `revision` and `index` say which record stores the link and where.
    """
    names = {record.id: record.data["name"] for record in records}
    links = {record.id: [] for record in records}
    for record in records:
        for index, link in enumerate(record.data.get("relationships", [])):
            target = link.get("id")
            known = target in names
            name = link.get("name") or names.get(target, "Unavailable Contact")
            role = inverse(link["type"])
            entry = {
                "type": link["type"],
                "name": name,
                "label": describe(role, name) if role else f"{link['type']}: {name}",
                "owner": record.id,
                "revision": record.revision,
                "index": index,
            }
            links[record.id].append(entry | ({"id": target} if known else {}))
    for record in records:
        for index, link in enumerate(record.data.get("relationships", [])):
            target = link.get("id")
            if target not in names:
                continue
            kind = inverse(link["type"])
            if kind and any(
                entry.get("id") == record.id
                and entry["type"].strip().casefold() == kind.casefold()
                for entry in links[target]
            ):
                continue
            label = describe(link["type"], record.data["name"])
            links[target].append(
                {
                    "type": kind or label,
                    "name": record.data["name"],
                    "label": label,
                    "id": record.id,
                    "owner": record.id,
                    "revision": record.revision,
                    "index": index,
                }
            )
    return {identifier: entries for identifier, entries in links.items() if entries}
