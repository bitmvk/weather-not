package io.github.bitmvk.weathernot

import android.Manifest
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import dev.rune.RuneActivity

/**
 * Hosts the app and finds the phone's rough position with Android's own location service, so it
 * works without Google Play services. The Rust half is `src/location.rs`.
 */
class MainActivity : RuneActivity() {
    private val main = Handler(Looper.getMainLooper())
    private var listener: LocationListener? = null
    private val giveUp = Runnable { finish(newestKnown()) }

    /** Lets Rust call [locate] on this activity. */
    private external fun nativeReady()

    /** Answers a [locate] call. */
    private external fun nativeLocated(status: Int, lat: Double, lon: Double)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        nativeReady()
    }

    /**
     * Whatever was changed in the app, such as the city, shows on the home screen right away. The
     * download that takes may outlast the app, so the widget has its own.
     */
    override fun onStop() {
        super.onStop()
        val context = applicationContext
        Widgets.later { Widgets.refresh(context) }
    }

    override fun onDestroy() {
        stopListening()
        super.onDestroy()
    }

    /** Called from Rust, on any thread. With [mayPrompt], asks for permission when it is missing. */
    fun locate(mayPrompt: Boolean) {
        main.post {
            when {
                isAllowed() -> find()
                mayPrompt -> requestPermissions(arrayOf(PERMISSION), REQUEST)
                else -> nativeLocated(DENIED, 0.0, 0.0)
            }
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        if (requestCode != REQUEST) {
            super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        } else if (isAllowed()) {
            find()
        } else {
            nativeLocated(DENIED, 0.0, 0.0)
        }
    }

    private fun isAllowed() = checkSelfPermission(PERMISSION) == PackageManager.PERMISSION_GRANTED

    private fun manager() = getSystemService(LocationManager::class.java)

    /** Every other provider refuses apps with only approximate access on Android 11 and older. */
    private fun providers(): List<String> =
        listOf("fused", LocationManager.NETWORK_PROVIDER)
            .filter { it in manager().allProviders && manager().isProviderEnabled(it) }

    private fun newestKnown(): Location? = try {
        providers().mapNotNull { manager().getLastKnownLocation(it) }.maxByOrNull { it.time }
    } catch (_: SecurityException) {
        null
    }

    private fun find() {
        val known = newestKnown()
        if (known != null && System.currentTimeMillis() - known.time < FRESH_MS) return finish(known)
        stopListening()
        val listener = object : LocationListener {
            override fun onLocationChanged(location: Location) = finish(location)

            // Android 10 and older crash without these.
            @Deprecated("Unused by newer Android")
            override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}

            override fun onProviderEnabled(provider: String) {}

            override fun onProviderDisabled(provider: String) {}
        }
        try {
            val providers = providers()
            if (providers.isEmpty()) return finish(known)
            this.listener = listener
            providers.forEach { manager().requestLocationUpdates(it, 0L, 0f, listener, Looper.getMainLooper()) }
            main.postDelayed(giveUp, TIMEOUT_MS)
        } catch (_: SecurityException) {
            finish(known)
        }
    }

    private fun finish(location: Location?) {
        stopListening()
        if (location == null) nativeLocated(NOT_FOUND, 0.0, 0.0) else nativeLocated(FOUND, location.latitude, location.longitude)
    }

    private fun stopListening() {
        main.removeCallbacks(giveUp)
        listener?.let { manager().removeUpdates(it) }
        listener = null
    }

    private companion object {
        const val PERMISSION = Manifest.permission.ACCESS_COARSE_LOCATION
        const val REQUEST = 41
        const val FRESH_MS = 30 * 60 * 1000L
        const val TIMEOUT_MS = 12_000L

        // Matches `nativeLocated` in src/location.rs.
        const val FOUND = 0
        const val DENIED = 1
        const val NOT_FOUND = 2
    }
}
