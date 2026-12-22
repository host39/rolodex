package com.host39.rolodex

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.spec.GCMParameterSpec

/**
 * The server address, token and vault key, sealed by a key that never leaves the phone's secure
 * hardware. Every use of that key needs a fingerprint or the screen lock.
 */
class VaultStore(context: Context) {
    private val file = File(context.noBackupFilesDir, "vault")
    private val keys = KeyStore.getInstance(STORE).apply { load(null) }

    val connected
        get() = file.exists()

    /** A cipher to approve and pass to [save]. */
    fun sealing(): Cipher {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                    ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                )
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setUserAuthenticationRequired(true)
                .setUserAuthenticationParameters(
                    0,
                    KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL,
                )
                .build()
        )
        return cipher().apply { init(Cipher.ENCRYPT_MODE, generator.generateKey()) }
    }

    fun save(cipher: Cipher, vault: String) =
        file.writeBytes(cipher.iv + cipher.doFinal(vault.toByteArray()))

    /** A cipher to approve and pass to [read]. Fails once the screen lock was removed. */
    fun opening(): Cipher {
        val key = keys.getKey(ALIAS, null) ?: throw GeneralSecurityException()
        val nonce = file.readBytes().copyOf(NONCE)
        return cipher().apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, nonce)) }
    }

    fun read(cipher: Cipher) = String(cipher.doFinal(file.readBytes().drop(NONCE).toByteArray()))

    fun forget() {
        file.delete()
        keys.deleteEntry(ALIAS)
    }

    private fun cipher() = Cipher.getInstance("AES/GCM/NoPadding")

    private companion object {
        const val STORE = "AndroidKeyStore"
        const val ALIAS = "vault"
        const val NONCE = 12
    }
}
