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
 * One secret of the page, sealed by a key that never leaves the phone's secure hardware. Every use
 * of that key needs a fingerprint or the screen lock.
 */
class SecretStore(context: Context) {
  private val file = File(context.noBackupFilesDir, "secret")
  private val keys = KeyStore.getInstance(STORE).apply { load(null) }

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

  fun save(cipher: Cipher, secret: String) =
    file.writeBytes(cipher.iv + cipher.doFinal(secret.toByteArray()))

  /** A cipher to approve and pass to [read]. Nothing once the screen lock was removed. */
  fun opening(): Cipher? =
    try {
      val key = keys.getKey(ALIAS, null)
      if (key == null || !file.exists()) null
      else {
        val nonce = file.readBytes().copyOf(NONCE)
        cipher().apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, nonce)) }
      }
    } catch (_: GeneralSecurityException) {
      null
    }

  fun read(cipher: Cipher) = String(cipher.doFinal(file.readBytes().drop(NONCE).toByteArray()))

  fun forget() {
    file.delete()
    keys.deleteEntry(ALIAS)
  }

  private fun cipher() = Cipher.getInstance("AES/GCM/NoPadding")

  private companion object {
    const val STORE = "AndroidKeyStore"
    const val ALIAS = "secret"
    const val NONCE = 12
  }
}
