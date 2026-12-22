"""Local contact filters, applied only after authenticated decryption."""

from calendar import monthrange
from datetime import date

from .model import check_text, require


def check_days(days):
    require(type(days) is int and 1 <= days <= 366, "Invalid date window")


def upcoming_dates(data, *, today=None, days=30):
    check_days(days)
    today = today or date.today()
    results = []
    for label, value in data.get("dates", {}).items():
        event = date.fromisoformat(value)
        if event < today and any(
            word in label.casefold() for word in ("birthday", "anniversary")
        ):
            year = today.year + int((event.month, event.day) < (today.month, today.day))
            if year > date.max.year:
                continue
            event = event.replace(
                year=year, day=min(event.day, monthrange(year, event.month)[1])
            )
        if 0 <= (event - today).days <= days:
            results.append({"label": label, "date": event.isoformat()})
    return sorted(results, key=lambda item: (item["date"], item["label"].casefold()))


class Filters:
    def __init__(self, filters, days):
        check_days(days)
        self.days = days
        self.today = date.today()
        self.criteria = {}
        if filters is None:
            return
        require(isinstance(filters, dict), "Expected search filters")
        for key, value in filters.items():
            if key in ("starred", "upcoming", "phone_sync", "hasPhoto"):
                require(type(value) is bool, "Expected a filter flag")
            elif key == "birthdayMonth":
                require(type(value) is int and 1 <= value <= 12, "Invalid month")
            else:
                require(
                    key
                    in ("met", "employer", "relationship", "tag", "city", "hasCustom"),
                    "Unknown filter",
                )
                choices = value if isinstance(value, list) else [value]
                require(1 <= len(choices) <= 100, "Choose 1 to 100 filter values")
                for choice in choices:
                    check_text(choice)
                value = {choice.strip().casefold() for choice in choices}
            self.criteria[key] = value

    def matches(self, data):
        return all(
            self._match(data, key, value) for key, value in self.criteria.items()
        )

    def _match(self, data, key, value):
        if key in ("starred", "phone_sync"):
            return data.get(key, False) == value
        if key == "hasPhoto":
            return bool(data.get("photos")) == value
        if key == "upcoming":
            return bool(upcoming_dates(data, today=self.today, days=self.days)) == value
        if key == "birthdayMonth":
            return any(
                "birthday" in label.casefold()
                and date.fromisoformat(content).month == value
                for label, content in data.get("dates", {}).items()
            )
        if key == "hasCustom":
            return any(
                label.strip().casefold() in value for label in data.get("custom", {})
            )
        if key == "city":
            return any(
                label.strip().casefold() == "city"
                and any(choice in content.casefold() for choice in value)
                for label, content in data.get("custom", {}).items()
            )
        if key == "relationship":
            return any(
                link["type"].strip().casefold() in value
                for link in data.get("relationships", [])
            )
        if key == "tag":
            return any(tag.strip().casefold() in value for tag in data.get("tags", []))
        if key == "employer":
            employer = data.get("employer", "").casefold()
            return any(choice in employer for choice in value)
        return data.get("met", "").strip().casefold() in value


def facets(records):
    """Count the values each text filter can take, most used first."""
    found = {
        key: {}
        for key in ("met", "tag", "relationship", "employer", "city", "hasCustom")
    }
    for record in records:
        data = record.data
        custom = data.get("custom", {})
        values = {
            "met": [data.get("met", "")],
            "tag": data.get("tags", []),
            "relationship": [link["type"] for link in data.get("relationships", [])],
            "employer": [data.get("employer", "")],
            "city": [
                content
                for label, content in custom.items()
                if label.strip().casefold() == "city"
            ],
            "hasCustom": list(custom),
        }
        for key, texts in values.items():
            # A contact counts once per value, under the first spelling seen.
            for text in {
                text.strip().casefold(): text.strip() for text in texts
            }.values():
                if text:
                    entry = found[key].setdefault(
                        text.casefold(), {"value": text, "count": 0}
                    )
                    entry["count"] += 1
    return {
        key: sorted(
            entries.values(),
            key=lambda item: (-item["count"], item["value"].casefold()),
        )
        for key, entries in found.items()
    }
