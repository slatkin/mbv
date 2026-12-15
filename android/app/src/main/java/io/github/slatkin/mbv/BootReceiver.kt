package io.github.slatkin.mbv

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/**
 * Starts [MpvService] after boot (design D5).
 *
 * Android 16+ can refuse a `mediaPlayback` foreground service from
 * `BOOT_COMPLETED`; every refusal is caught and logged so the app process
 * never crashes on boot (verified in the spike, commit `6436e5e15`), and the
 * service starts when the user next opens the app.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        try {
            val service = Intent(context, MpvService::class.java)
                .putExtra(MpvService.EXTRA_BOOT, true)
            context.startForegroundService(service)
        } catch (error: Exception) {
            Log.w(TAG, "boot start refused", error)
        }
    }

    private companion object {
        const val TAG = "mbv"
    }
}
