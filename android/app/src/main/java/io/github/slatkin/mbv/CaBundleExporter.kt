package io.github.slatkin.mbv

import android.content.Context
import android.util.Base64
import android.util.Log
import java.io.File
import java.security.KeyStore
import java.security.cert.Certificate
import java.security.cert.X509Certificate

/**
 * Exports the device trust store into one PEM bundle for `libmpv` and Rust
 * OpenSSL (design D4).
 *
 * Android keeps system CAs as individual files under `/system/etc/security/cacerts`
 * (and `/apex/com.android.conscrypt/cacerts` on Android 14+), while mpv's
 * `tls-ca-file` and `SSL_CERT_FILE` both want a single PEM file. The export
 * reads `AndroidCAStore` and writes `filesDir/cacerts.pem` atomically, so a
 * reader never sees a half-written bundle.
 */
object CaBundleExporter {
    private const val TAG = "mbv"
    internal const val BUNDLE_NAME = "cacerts.pem"

    /**
     * Writes the bundle and returns its absolute path, or null when the device
     * store could not be read; callers then run without a CA bundle and HTTPS
     * verification fails with the spike's TLS error.
     */
    fun export(context: Context): String? {
        val bundle = File(context.filesDir, BUNDLE_NAME)
        val temp = File(context.filesDir, "$BUNDLE_NAME.tmp")
        try {
            val keyStore = KeyStore.getInstance("AndroidCAStore").apply { load(null) }
            val certificates = keyStore.aliases().toList().mapNotNull(keyStore::getCertificate)
            writePem(temp, certificates)
            if (!temp.renameTo(bundle)) {
                bundle.delete()
                if (!temp.renameTo(bundle)) {
                    Log.e(TAG, "could not move $temp over $bundle")
                    temp.delete()
                    return null
                }
            }
            return bundle.absolutePath
        } catch (error: Exception) {
            Log.e(TAG, "CA bundle export failed", error)
            temp.delete()
            return null
        }
    }

    private fun writePem(target: File, certificates: List<Certificate>) {
        target.outputStream().bufferedWriter(Charsets.US_ASCII).use { out ->
            for (certificate in certificates) {
                if (certificate !is X509Certificate) continue
                out.write("-----BEGIN CERTIFICATE-----\n")
                out.write(Base64.encodeToString(certificate.encoded, Base64.DEFAULT))
                out.write("-----END CERTIFICATE-----\n")
            }
        }
    }
}
