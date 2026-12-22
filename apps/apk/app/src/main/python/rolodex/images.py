"""Photo checks and thumbnails from the platform's decoder, `Photos.kt`."""

from com.host39.rolodex import Photos
from java.io import IOException


class InvalidPhoto(Exception):
    pass


def check(payload: bytes, mime: str):
    """Decode the whole photo, so a damaged or oversized one is never saved."""
    if not Photos.valid(payload, mime):
        raise InvalidPhoto


def thumbnail(payload: bytes, mime: str) -> bytes:
    """A small upright JPEG without the original metadata."""
    try:
        return bytes(Photos.thumbnail(payload))
    except IOException:
        raise InvalidPhoto from None
