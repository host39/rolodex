package com.host39.rolodex

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private val frame: View
    get() = findViewById<ViewGroup>(android.R.id.content)

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // The recent apps screen would show contacts.
    setRecentsScreenshotEnabled(false)
    ViewCompat.setOnApplyWindowInsetsListener(frame) { view, insets ->
      val space =
        insets.getInsets(
          WindowInsetsCompat.Type.systemBars() or
            WindowInsetsCompat.Type.displayCutout() or
            WindowInsetsCompat.Type.ime()
        )
      view.setPadding(space.left, space.top, space.right, space.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    onBackPressedDispatcher.addCallback(
      this,
      object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
          webView.evaluateJavascript("window.rolodexBack?.() ?? false") {
            if (it != "true") moveTaskToBack(true)
          }
        }
      },
    )
  }

  /** The bars take the page's own background. */
  fun paint(color: Int, dark: Boolean) {
    frame.setBackgroundColor(color)
    val bars = WindowCompat.getInsetsController(window, frame)
    bars.isAppearanceLightStatusBars = !dark
    bars.isAppearanceLightNavigationBars = !dark
  }
}
