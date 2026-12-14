package io.github.slatkin.mbvspike

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Probe 4 entry point (design D6.4): `BOOT_COMPLETED` asks for [MpvService] as a foreground
 * service, which Android 15's boot rule decides whether to allow.
 *
 * Both sides log instead of throwing, because the exception class name is the measurement:
 * a receiver that threw would bury it in a stack trace. `BOOT_COMPLETED` is protected, so a
 * non-root `adb shell am broadcast` cannot fake this path.
 */
class BootReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context?, intent: Intent?) {
        if (intent?.action != Intent.ACTION_BOOT_COMPLETED) {
            return
        }
        if (context == null) {
            SpikeLog.probe("boot", false, "receiver context=null")
            return
        }
        try {
            context.startForegroundService(
                Intent(context, MpvService::class.java).putExtra(EXTRA_BOOT, true),
            )
        } catch (e: Exception) {
            SpikeLog.probe("boot", false, "receiver ${e.javaClass.simpleName}: ${e.message}")
        }
    }
}
