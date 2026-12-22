package com.host39.rolodex

import android.Manifest
import android.app.Activity
import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import android.hardware.biometrics.BiometricPrompt
import android.net.Uri
import android.os.CancellationSignal
import android.util.Base64
import androidx.activity.result.ActivityResult
import app.tauri.PermissionState
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.crypto.Cipher

@InvokeArg
class KeepArgs {
  lateinit var secret: String
}

@InvokeArg
class SaveArgs {
  lateinit var name: String
  lateinit var content: String
}

@InvokeArg
class VisitArgs {
  lateinit var address: String
}

@InvokeArg
class NameArgs {
  lateinit var id: String
  lateinit var source: String
  lateinit var name: String
  var numbers: List<String> = emptyList()
  var photo: String? = null
}

@InvokeArg
class UnnameArgs {
  lateinit var id: String
}

@InvokeArg
class PaintArgs {
  lateinit var color: String
  var dark = false
}

/** Answers the page (`apps/web/src/shell.ts`). */
@TauriPlugin(
  permissions =
    [
      Permission(
        strings = [Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS],
        alias = "contacts",
      )
    ]
)
class ShellPlugin(private val activity: Activity) : Plugin(activity) {
  private val store = SecretStore(activity)
  private val phoneBook = PhoneBook(activity)
  /** Contacts are slow to write, so they never hold up the screen. */
  private val background = Executors.newSingleThreadExecutor()

  /** Every authority that the phone trusts, those that its owner added included. */
  @Command
  fun trusted(invoke: Invoke) {
    val authorities = KeyStore.getInstance("AndroidCAStore").apply { load(null) }
    val certificates = JSArray()
    for (alias in authorities.aliases())
      certificates.put(
        Base64.encodeToString(authorities.getCertificate(alias).encoded, Base64.NO_WRAP)
      )
    invoke.resolve(JSObject().put("certificates", certificates))
  }

  /** Answers false when the owner refuses or has no screen lock, and then nothing is kept. */
  @Command
  fun keep(invoke: Invoke) {
    val secret = invoke.parseArgs(KeepArgs::class.java).secret
    val done = { kept: Boolean ->
      if (!kept) store.forget()
      invoke.resolve(JSObject().put("kept", kept))
    }
    if (!activity.getSystemService(KeyguardManager::class.java).isDeviceSecure) return done(false)
    try {
      approve(R.string.keep_title, store.sealing(), { done(false) }) {
        store.save(it, secret)
        done(true)
      }
    } catch (_: GeneralSecurityException) {
      done(false)
    }
  }

  /** Answers with the secret, with `refused`, or with nothing when it is not there anymore. */
  @Command
  fun recall(invoke: Invoke) {
    val cipher =
      store.opening()
        ?: run {
          store.forget()
          return invoke.resolve(JSObject())
        }
    approve(R.string.recall_title, cipher, { invoke.resolve(JSObject().put("refused", true)) }) {
      invoke.resolve(JSObject().put("secret", store.read(it)))
    }
  }

  @Command
  fun forget(invoke: Invoke) {
    store.forget()
    invoke.resolve()
  }

  /** Asks where to put a file. */
  @Command
  fun save(invoke: Invoke) {
    val intent =
      Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("application/octet-stream")
        .putExtra(Intent.EXTRA_TITLE, invoke.parseArgs(SaveArgs::class.java).name)
    startActivityForResult(invoke, intent, "write")
  }

  @ActivityCallback
  fun write(invoke: Invoke, result: ActivityResult) {
    // Closing the picker is a choice, not a failure.
    val file = result.data?.data ?: return invoke.resolve()
    val content = Base64.decode(invoke.parseArgs(SaveArgs::class.java).content, Base64.DEFAULT)
    try {
      val output = activity.contentResolver.openOutputStream(file, "wt") ?: throw IOException()
      output.use { it.write(content) }
      invoke.resolve()
    } catch (_: IOException) {
      invoke.reject("Cannot Save the File")
    }
  }

  /** Opens a link of a contact in the app that handles it. */
  @Command
  fun visit(invoke: Invoke) {
    val address = Uri.parse(invoke.parseArgs(VisitArgs::class.java).address)
    if (address.scheme in setOf("https", "http", "tel", "sms", "mailto"))
      try {
        activity.startActivity(Intent(Intent.ACTION_VIEW, address))
      } catch (_: ActivityNotFoundException) {
        // No app on this phone opens the link.
      }
    invoke.resolve()
  }

  /** Whether the app may write the phone's contacts. */
  @Command
  fun allowed(invoke: Invoke) {
    val granted = getPermissionState("contacts") == PermissionState.GRANTED
    invoke.resolve(JSObject().put("allowed", granted))
  }

  @Command fun allow(invoke: Invoke) = requestPermissionForAlias("contacts", invoke, "answered")

  @PermissionCallback fun answered(invoke: Invoke) = allowed(invoke)

  /** What each entry of Rolodex among the phone's contacts was written from. */
  @Command
  fun names(invoke: Invoke) = later(invoke) {
    val entries = JSObject()
    for ((id, source) in phoneBook.list()) entries.put(id, source)
    JSObject().put("entries", entries)
  }

  @Command
  fun name(invoke: Invoke) = later(invoke) {
    val args = invoke.parseArgs(NameArgs::class.java)
    val photo = args.photo?.let { Base64.decode(it, Base64.DEFAULT) }
    phoneBook.write(args.id, args.source, args.name, args.numbers, photo)
    JSObject()
  }

  @Command
  fun unname(invoke: Invoke) = later(invoke) {
    phoneBook.remove(invoke.parseArgs(UnnameArgs::class.java).id)
    JSObject()
  }

  @Command
  fun clear(invoke: Invoke) = later(invoke) {
    phoneBook.clear()
    JSObject()
  }

  private fun later(invoke: Invoke, work: () -> JSObject) =
    background.execute {
      try {
        invoke.resolve(work())
      } catch (_: Exception) {
        invoke.reject("Cannot Reach the Contacts of This Phone")
      }
    }

  @Command
  fun paint(invoke: Invoke) {
    val args = invoke.parseArgs(PaintArgs::class.java)
    activity.runOnUiThread {
      (activity as MainActivity).paint(Color.parseColor(args.color), args.dark)
      invoke.resolve()
    }
  }

  private fun approve(
    title: Int,
    cipher: Cipher,
    refused: () -> Unit,
    approved: (Cipher) -> Unit,
  ) {
    val callback =
      object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) =
          approved(cipher)

        override fun onAuthenticationError(code: Int, text: CharSequence) = refused()
      }
    BiometricPrompt.Builder(activity)
      .setTitle(activity.getString(title))
      .setAllowedAuthenticators(BIOMETRIC_STRONG or DEVICE_CREDENTIAL)
      .build()
      .authenticate(
        BiometricPrompt.CryptoObject(cipher),
        CancellationSignal(),
        activity.mainExecutor,
        callback,
      )
  }
}
