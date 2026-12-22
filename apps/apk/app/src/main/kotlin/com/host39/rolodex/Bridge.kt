package com.host39.rolodex

import android.app.KeyguardManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import android.util.Base64
import java.security.GeneralSecurityException
import javax.crypto.Cipher
import org.json.JSONObject

/** Answers the page's requests, `apps/web/src/phone.ts`. An empty `error` means cancelled. */
class Bridge(private val activity: MainActivity) {
    private val store = VaultStore(activity)

    fun answer(message: String, reply: (String) -> Unit) {
        val request = JSONObject(message)
        val done = { result: JSONObject ->
            reply(result.put("id", request.getInt("id")).toString())
        }
        when (request.getString("action")) {
            "status" -> done(status())
            "connect" -> connect(request.getJSONObject("vault").toString(), done)
            "unlock" -> unlock(request.getBoolean("screenLock"), done)
            "forget" -> {
                store.forget()
                Engine.forget { done(JSONObject()) }
            }
            "save" ->
                activity.saveFile(
                    request.getString("name"),
                    request.getString("mime"),
                    Base64.decode(request.getString("data"), Base64.DEFAULT),
                ) {
                    done(if (it) JSONObject() else failure("Cannot Save the File"))
                }
            "bars" -> {
                activity.paintBars(request.getString("color"), request.getBoolean("dark"))
                done(JSONObject())
            }
        }
    }

    private fun failure(text: String) = JSONObject().put("error", text)

    private fun status(): JSONObject {
        val biometrics = activity.getSystemService(BiometricManager::class.java)
        val fingerprint =
            biometrics.canAuthenticate(BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS
        return JSONObject().put("connected", store.connected).put("fingerprint", fingerprint)
    }

    private fun connect(vault: String, done: (JSONObject) -> Unit) {
        if (!activity.getSystemService(KeyguardManager::class.java).isDeviceSecure)
            return done(failure("Set a Screen Lock on This Phone First. It Protects Your Vault Key."))
        Engine.unlock(vault, first = true) { opened ->
            if (opened.has("error")) return@unlock done(opened)
            val refuse = { reason: String -> Engine.forget { done(failure(reason)) } }
            approve(R.string.protect_title, store.sealing(), screenLock = false, refuse) { cipher ->
                store.save(cipher, vault)
                done(opened)
            }
        }
    }

    private fun unlock(screenLock: Boolean, done: (JSONObject) -> Unit) {
        val cipher =
            try {
                store.opening()
            } catch (_: GeneralSecurityException) {
                store.forget()
                return done(failure("Your Screen Lock Changed. Connect This Phone Again."))
            }
        val refuse = { reason: String -> done(failure(reason)) }
        approve(R.string.unlock_title, cipher, screenLock, refuse) {
            Engine.unlock(store.read(it), first = false, done)
        }
    }

    private fun approve(
        title: Int,
        cipher: Cipher,
        screenLock: Boolean,
        refused: (String) -> Unit,
        approved: (Cipher) -> Unit,
    ) {
        val callback =
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) =
                    approved(cipher)

                override fun onAuthenticationError(code: Int, text: CharSequence) =
                    refused(
                        when (code) {
                            BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
                            BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED -> ""
                            else -> text.toString()
                        }
                    )
            }
        BiometricPrompt.Builder(activity)
            .setTitle(activity.getString(title))
            .setAllowedAuthenticators(
                if (screenLock) DEVICE_CREDENTIAL else BIOMETRIC_STRONG or DEVICE_CREDENTIAL
            )
            .build()
            .authenticate(
                BiometricPrompt.CryptoObject(cipher),
                CancellationSignal(),
                activity.mainExecutor,
                callback,
            )
    }
}
