"""Photo checks and thumbnails. The Android app replaces this module with the platform's decoder."""

import io
import struct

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
            # Phones put a second picture, such as a depth map, behind the first one of a JPEG.
            animated = mime != "image/jpeg" and getattr(image, "is_animated", False)
            if image.width * image.height > MAX_PIXELS or animated:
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


def upright(image: Image.Image) -> Image.Image:
    """Turn a photo as its metadata says. One with damaged metadata stays as it is."""
    try:
        return ImageOps.exif_transpose(image)
    except (SyntaxError, ValueError, KeyError, TypeError, OSError, struct.error):
        return image


def thumbnail(payload: bytes, mime: str) -> bytes:
    """A small upright JPEG without the original metadata."""
    try:
        with Image.open(io.BytesIO(payload), formats=[FORMATS[mime]]) as image:
            image.draft("RGB", (THUMBNAIL * 2, THUMBNAIL * 2))
            small = upright(image).convert("RGBA")
    except (
        ValueError,
        OSError,
        SyntaxError,
        Image.DecompressionBombError,
        OverflowError,
    ):
        raise InvalidPhoto from None
    small.thumbnail((THUMBNAIL, THUMBNAIL))
    flat = Image.new("RGB", small.size, "white")
    flat.paste(small, mask=small)
    output = io.BytesIO()
    flat.save(output, format="JPEG", quality=85)
    return output.getvalue()
