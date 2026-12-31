package `in`.alm.trial

import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.IntentSender
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.net.Uri
import android.os.Build
import android.print.PrintJobInfo
import android.print.PrintManager
import android.provider.Settings
import android.util.Log
import android.webkit.WebView
import androidx.core.content.ContextCompat
import java.io.File

/**
 * Installs the app's own new version: the one file Rust downloaded and checked, and no other.
 * What comes of it goes to the page as one word that Rust knows (`window.almInstalled` in
 * glue.js); after a success Android closes the app, so nothing is said.
 */
class UpdateInstaller(private val activity: MainActivity, private val webView: WebView) {
  /** [ask]: the person pressed Update now, so a page of Android's settings may be opened. */
  fun start(ask: Boolean) {
    activity.runOnUiThread {
      if (isPrinting()) {
        answer("printing")
      } else if (Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()) {
        if (ask) allow()
        answer("not-allowed")
      } else {
        Thread {
          try {
            install()
          } catch (error: Exception) {
            Log.w(TAG, error)
            answer("not-installed")
          }
        }.start()
      }
    }
  }

  // A job that waits for its printer (paper, a connection) is Android's own by then.
  private fun isPrinting() = activity.getSystemService(PrintManager::class.java).printJobs.any {
    it.info.state in PrintJobInfo.STATE_CREATED..PrintJobInfo.STATE_STARTED
  }

  private fun allow() {
    val page = Intent(
      Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
      Uri.parse("package:${activity.packageName}"),
    )
    try {
      activity.startActivity(page)
    } catch (error: ActivityNotFoundException) {
      Log.w(TAG, error)
    }
  }

  private fun install() {
    val file = File(activity.dataDir, "updates/new-version.bin")
    val installer = activity.packageManager.packageInstaller
    // A try that was broken off keeps its copy of the file until it is given up.
    installer.mySessions.forEach { installer.abandonSession(it.sessionId) }
    val params = SessionParams(SessionParams.MODE_FULL_INSTALL).apply {
      setAppPackageName(activity.packageName)
      setSize(file.length())
      if (Build.VERSION.SDK_INT >= 31) {
        setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
      }
    }
    val id = installer.createSession(params)
    installer.openSession(id).use { session ->
      session.openWrite("app", 0, file.length()).use { output ->
        file.inputStream().use { input -> input.copyTo(output) }
        session.fsync(output)
      }
      session.commit(listen(id))
    }
  }

  /** Where Android says how session [id] goes: only Android can send it there. */
  private fun listen(id: Int): IntentSender {
    val action = "${activity.packageName}.UPDATE_ANSWER"
    val receiver = object : BroadcastReceiver() {
      override fun onReceive(context: Context, intent: Intent) {
        if (intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1) != id) return
        val status =
          intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) return question(intent)
        activity.unregisterReceiver(this)
        Log.i(TAG, "$status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
        when (status) {
          PackageInstaller.STATUS_SUCCESS -> {}
          PackageInstaller.STATUS_FAILURE_ABORTED -> answer("declined")
          PackageInstaller.STATUS_FAILURE_STORAGE -> answer("no-space")
          else -> answer("not-installed")
        }
      }
    }
    ContextCompat.registerReceiver(
      activity,
      receiver,
      IntentFilter(action),
      ContextCompat.RECEIVER_NOT_EXPORTED,
    )
    // Android writes its answer into the intent, so it must be mutable; it names this app.
    val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
    return PendingIntent.getBroadcast(
      activity,
      id,
      Intent(action).setPackage(activity.packageName),
      PendingIntent.FLAG_UPDATE_CURRENT or mutable,
    ).intentSender
  }

  /** Opens Android's question whether to install the version. */
  private fun question(intent: Intent) {
    @Suppress("DEPRECATION") // The typed form is there from Android 13 on.
    val question = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
    try {
      activity.startActivity(question)
    } catch (error: Exception) {
      Log.w(TAG, error)
      answer("not-installed")
    }
  }

  private fun answer(word: String) {
    activity.runOnUiThread {
      webView.evaluateJavascript("window.almInstalled && window.almInstalled(\"$word\")", null)
    }
  }

  private companion object {
    const val TAG = "ALM update"
  }
}
