package com.host39.rolodex

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.window.OnBackInvokedDispatcher
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.IOException

/** Shows the web app from the client inside this app, and gives it the phone's parts. */
class MainActivity : Activity() {
    private lateinit var frame: FrameLayout
    private lateinit var web: WebView
    private var chosen: ValueCallback<Array<Uri>>? = null
    private var saving: Pair<String, (Boolean) -> Unit>? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.setDecorFitsSystemWindows(false)
        window.isNavigationBarContrastEnforced = false
        // The recent apps screen would show contacts.
        setRecentsScreenshotEnabled(false)
        frame = FrameLayout(this)
        frame.setOnApplyWindowInsetsListener { view, insets ->
            val space =
                insets.getInsets(
                    WindowInsets.Type.systemBars() or
                        WindowInsets.Type.displayCutout() or
                        WindowInsets.Type.ime()
                )
            view.setPadding(space.left, space.top, space.right, space.bottom)
            WindowInsets.CONSUMED
        }
        setContentView(frame)
        Engine.start(applicationContext) { origin ->
            if (isDestroyed) return@start
            if (origin.isEmpty()) stop(R.string.port_taken) else show(origin)
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun show(origin: String) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER))
            return stop(R.string.old_webview)
        val bridge = Bridge(this)
        web = WebView(this)
        web.setBackgroundColor(Color.TRANSPARENT)
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowContentAccess = false
            allowFileAccess = false
        }
        web.webViewClient = Links(origin)
        web.webChromeClient = Files()
        WebViewCompat.addWebMessageListener(web, "rolodexPhone", setOf(origin)) { _, message, _, main, reply ->
            if (main) message.data?.let { bridge.answer(it, reply::postMessage) }
        }
        frame.addView(web)
        onBackInvokedDispatcher.registerOnBackInvokedCallback(
            OnBackInvokedDispatcher.PRIORITY_DEFAULT
        ) {
            web.evaluateJavascript("window.rolodexBack?.() ?? false") {
                if (it != "true") moveTaskToBack(true)
            }
        }
        web.loadUrl(origin)
    }

    private fun stop(reason: Int) {
        AlertDialog.Builder(this)
            .setTitle(R.string.cannot_start)
            .setMessage(reason)
            .setPositiveButton(R.string.close) { _, _ -> finish() }
            .setCancelable(false)
            .show()
    }

    override fun onDestroy() {
        frame.removeAllViews()
        if (::web.isInitialized) web.destroy()
        super.onDestroy()
    }

    /** The bars take the page's own background. */
    fun paintBars(color: String, dark: Boolean) {
        frame.setBackgroundColor(Color.parseColor(color))
        val bars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
        window.insetsController?.setSystemBarsAppearance(if (dark) 0 else bars, bars)
    }

    /** Asks where to put the file. Answers false when it was not written. */
    fun saveFile(name: String, text: String, done: (Boolean) -> Unit) {
        saving = text to done
        val intent =
            Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json")
                .putExtra(Intent.EXTRA_TITLE, name)
        startActivityForResult(intent, SAVE)
    }

    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        super.onActivityResult(request, result, data)
        if (request == CHOOSE) {
            val clip = data?.clipData
            val files =
                if (clip != null) List(clip.itemCount) { clip.getItemAt(it).uri }
                else listOfNotNull(data?.data)
            chosen?.onReceiveValue(files.toTypedArray())
            chosen = null
        }
        if (request == SAVE) {
            val (text, done) = saving ?: return
            saving = null
            // Closing the picker is a choice, not a failure.
            done(data?.data?.let { write(it, text) } ?: true)
        }
    }

    private fun write(file: Uri, text: String) =
        try {
            contentResolver.openOutputStream(file, "wt")?.use { it.write(text.toByteArray()) } != null
        } catch (_: IOException) {
            false
        }

    private inner class Links(private val origin: String) : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val url = request.url
            if ("${url.scheme}://${url.authority}" == origin) return false
            if (url.scheme in setOf("https", "http", "tel", "sms", "mailto"))
                try {
                    startActivity(Intent(Intent.ACTION_VIEW, url))
                } catch (_: ActivityNotFoundException) {
                    // No app on this phone opens the link.
                }
            return true
        }

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            recreate()
            return true
        }
    }

    private inner class Files : WebChromeClient() {
        override fun onShowFileChooser(
            view: WebView,
            callback: ValueCallback<Array<Uri>>,
            options: FileChooserParams,
        ): Boolean {
            chosen?.onReceiveValue(null)
            chosen = callback
            val intent =
                Intent(Intent.ACTION_GET_CONTENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                    .putExtra(
                        Intent.EXTRA_ALLOW_MULTIPLE,
                        options.mode == FileChooserParams.MODE_OPEN_MULTIPLE,
                    )
            // File managers know types, not extensions such as `.vcf`.
            val types = options.acceptTypes.filter { it.isNotBlank() }
            if (types.isNotEmpty() && types.all { "/" in it })
                intent.putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
            startActivityForResult(intent, CHOOSE)
            return true
        }
    }

    private companion object {
        const val CHOOSE = 1
        const val SAVE = 2
    }
}
