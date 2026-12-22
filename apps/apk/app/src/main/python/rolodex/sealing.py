"""AES-256-GCM from the platform's cipher, with the same sealed bytes as the desktop module."""

import os

from javax.crypto import BadPaddingException, Cipher
from javax.crypto.spec import GCMParameterSpec, SecretKeySpec

NONCE = 12
TAG = 16


class Tampered(Exception):
    """The key, the associated data or the sealed bytes do not belong together."""


class Sealer:
    def __init__(self, key: bytes):
        self._key = SecretKeySpec(key, "AES")

    def _run(self, mode, nonce, body, associated):
        cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(mode, self._key, GCMParameterSpec(TAG * 8, nonce))
        cipher.updateAAD(associated)
        return bytes(cipher.doFinal(body))

    def seal(self, body: bytes, associated: bytes) -> bytes:
        nonce = os.urandom(NONCE)
        return nonce + self._run(Cipher.ENCRYPT_MODE, nonce, body, associated)

    def open(self, sealed: bytes, associated: bytes) -> bytes:
        if len(sealed) < NONCE + TAG:
            raise Tampered
        try:
            return self._run(
                Cipher.DECRYPT_MODE, sealed[:NONCE], sealed[NONCE:], associated
            )
        except BadPaddingException:
            raise Tampered from None
