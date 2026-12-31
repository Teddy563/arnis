// Replaces the MainActivity that `tauri android init` writes (see .github/workflows/mobile.yml).
package com.louisdev.arnis

import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File

class MainActivity : TauriActivity() {
    private val main = Handler(Looper.getMainLooper())

    // Late, so that a run that ends at once cannot stop the service before it has started.
    private val stopGeneration = Runnable { stopService(Intent(this, GenerationService::class.java)) }

    /** While a world is made: the screen stays on and the service keeps the system from stopping it. */
    private fun generating(on: Boolean) {
        main.removeCallbacks(stopGeneration)
        if (on) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            try {
                ContextCompat.startForegroundService(this, Intent(this, GenerationService::class.java))
            } catch (e: IllegalStateException) {
                // the system refuses it while the app is not in front: the run goes on without
            }
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            main.postDelayed(stopGeneration, 1500)
        }
    }

    /** Hands a finished .mcworld to another app: `open` to one that opens it, else to share it. */
    private fun hand(path: String, open: Boolean): Boolean = try {
        val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", File(path))
        val intent = if (open) {
            Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/octet-stream")
        } else {
            Intent(Intent.ACTION_SEND).setType("application/octet-stream").putExtra(Intent.EXTRA_STREAM, uri)
        }
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(Intent.createChooser(intent, File(path).name).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        true
    } catch (e: ActivityNotFoundException) {
        false
    } catch (e: IllegalArgumentException) {
        false
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Keep the page clear of the status bar, the navigation bar, a cutout and the keyboard.
        val content = findViewById<android.view.View>(android.R.id.content)
        content.setBackgroundColor(Color.rgb(20, 20, 20))
        ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or
                    WindowInsetsCompat.Type.displayCutout() or
                    WindowInsetsCompat.Type.ime()
            )
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            WindowInsetsCompat.CONSUMED
        }
    }

    // Back closes what is open in the page first; with nothing open the app goes to the background.
    override fun onWebViewCreate(webView: WebView) {
        // The finished card's "Open folder": the system's Downloads screen, where Arnis' folder is.
        webView.addJavascriptInterface(object {
            @JavascriptInterface
            fun openFolder(): Boolean = try {
                startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS))
                true
            } catch (e: ActivityNotFoundException) {
                false
            }

            @JavascriptInterface
            fun busy(on: Boolean) = runOnUiThread { generating(on) }

            @JavascriptInterface
            fun open(path: String): Boolean = hand(path, true)

            @JavascriptInterface
            fun share(path: String): Boolean = hand(path, false)
        }, "ArnisAndroid")
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                webView.evaluateJavascript("window.arnisBack?.() === true") { closed ->
                    if (closed != "true") moveTaskToBack(true)
                }
            }
        })
    }
}
