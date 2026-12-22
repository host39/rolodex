"""Photo checks and thumbnails. The Android app replaces this module with the platform's decoder."""

import io

from PIL import Image, ImageOps

FORMATS = {"image/jpeg": "JPEG", "image/png": "PNG", "image/webp": "WEBP"}
MAX_PIXELS = 40_000_000
THUMBNAIL = 256


class InvalidPhoto(Exception):
    pass


def check(payload: bytes, mime: str):
    """Decode the whole photo, so a damaged or oversized one is never saved."""
    try:
        with Image.open(io.BytesIO(payload), formats=[FORMATS[mime]]) as image:
            if image.width * image.height > MAX_PIXELS or getattr(
                image, "is_animated", False
            ):
                raise InvalidPhoto
            image.load()
    except (
        KeyError,
        ValueError,
        OSError,
        SyntaxError,
        Image.DecompressionBombError,
        OverflowError,
    ):
        raise InvalidPhoto from None


def thumbnail(payload: bytes, mime: str) -> bytes:
    """A small upright JPEG without the original metadata."""
    with Image.open(io.BytesIO(payload), formats=[FORMATS[mime]]) as image:
        image.draft("RGB", (THUMBNAIL * 2, THUMBNAIL * 2))
        upright = ImageOps.exif_transpose(image).convert("RGBA")
    upright.thumbnail((THUMBNAIL, THUMBNAIL))
    flat = Image.new("RGB", upright.size, "white")
    flat.paste(upright, mask=upright)
    output = io.BytesIO()
    flat.save(output, format="JPEG", quality=85)
    return output.getvalue()
