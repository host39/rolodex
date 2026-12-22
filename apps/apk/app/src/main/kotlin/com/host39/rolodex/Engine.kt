package com.host39.rolodex

import android.content.Context
import android.os.Handler
import android.os.Looper
import com.chaquo.python.Python
import com.chaquo.python.android.AndroidPlatform
import java.io.File
import java.util.concurrent.Executors
import org.json.JSONObject

/** The trusted Python client, `rolodex_phone.py`. One per process, never on the main thread. */
class Engine private constructor(private val context: Context) {
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val summaries = File(context.noBackupFilesDir, "summaries")
    private val module by lazy {
        if (!Python.isStarted()) Python.start(AndroidPlatform(context))
        Python.getInstance().getModule("rolodex_phone")
    }

    private fun <Result> run(work: () -> Result, done: (Result) -> Unit) {
        worker.execute {
            val result = work()
            main.post { done(result) }
        }
    }

    /** Answers with the page's origin, empty when another app holds the port. */
    fun start(done: (String) -> Unit) = run({ module.callAttr("start").toString() }, done)

    /** Answers with `code` for the page, or with `error`. The first time it asks the server. */
    fun unlock(vault: String, first: Boolean, done: (JSONObject) -> Unit) =
        run({ JSONObject(module.callAttr("unlock", vault, summaries.path, first).toString()) }, done)

    fun forget(done: () -> Unit) =
        run({
            module.callAttr("lock")
            summaries.delete()
        }) { done() }

    companion object {
        private var engine: Engine? = null

        fun of(context: Context) =
            engine ?: Engine(context.applicationContext).also { engine = it }
    }
}
