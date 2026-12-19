package io.github.slatkin.mbv

import android.app.Application
import android.os.Build
import android.provider.Settings
import android.system.Os
import android.util.Log
import java.io.File

/**
 * Application entry point that initializes the `XDG_*`, `SSL_CERT_FILE`, and
 * `HOSTNAME` environment variables synchronously on process startup, before
 * any Activity, Service, or background Rust thread reads `mbv-config`.
 *
 * Without this, `NowPlayingScreen` or `SettingsScreen` calling
 * [MbvBridge.configJson] before `MpvService` finishes `startDaemon` would see
 * an unset `XDG_CONFIG_HOME`, fall back to `/root/.config/mbv`, and appear to
 * lose the persisted Emby setup.
 */
class MbvApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        val configDir = File(filesDir, MpvService.CONFIG_DIR_NAME).apply { mkdirs() }
        val stateDir = File(filesDir, MpvService.STATE_DIR_NAME).apply { mkdirs() }
        val runtimeDir = File(filesDir, CtrlClient.RUN_DIR).apply { mkdirs() }
        val caBundle = File(filesDir, CaBundleExporter.BUNDLE_NAME)

        setEnv("XDG_CONFIG_HOME", configDir.absolutePath)
        setEnv("XDG_STATE_HOME", stateDir.absolutePath)
        setEnv("XDG_DATA_HOME", stateDir.absolutePath)
        setEnv("XDG_CACHE_HOME", cacheDir.absolutePath)
        setEnv("XDG_RUNTIME_DIR", runtimeDir.absolutePath)
        setEnv("SSL_CERT_FILE", caBundle.absolutePath)
        deviceName()?.let { setEnv("HOSTNAME", it) }
        // MpvService may never reach startSnapclient() when the foreground start
        // is refused, but the UI still reads Snapclient.settings. init is
        // idempotent, so the service call stays.
        Snapclient.init(applicationContext)
    }

    private fun deviceName(): String? {
        val globalName = runCatching {
            Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)
        }.getOrNull()?.trim()
        if (!globalName.isNullOrEmpty()) return globalName
        return Build.MODEL?.trim()?.takeIf { it.isNotEmpty() }
    }

    private fun setEnv(name: String, value: String) {
        try {
            Os.setenv(name, value, true)
        } catch (error: Exception) {
            Log.w(TAG, "could not set $name", error)
        }
    }

    private companion object {
        const val TAG = "mbv"
    }
}
