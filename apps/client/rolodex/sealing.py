"""AES-256-GCM. The Android app replaces this module with the platform's cipher."""

import os

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

NONCE = 12


class Tampered(Exception):
    """The key, the associated data or the sealed bytes do not belong together."""


class Sealer:
    def __init__(self, key: bytes):
        self._cipher = AESGCM(key)

    def seal(self, body: bytes, associated: bytes) -> bytes:
        nonce = os.urandom(NONCE)
        return nonce + self._cipher.encrypt(nonce, body, associated)

    def open(self, sealed: bytes, associated: bytes) -> bytes:
        try:
            return self._cipher.decrypt(sealed[:NONCE], sealed[NONCE:], associated)
        except (InvalidTag, ValueError):
            raise Tampered from None
