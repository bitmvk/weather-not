package io.github.bitmvk.weathernot

import android.Manifest
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import dev.rune.RuneActivity

class MainActivity : RuneActivity() {
    private val main = Handler(Looper.getMainLooper())
    private var listener: LocationListener? = null
    private val giveUp = Runnable { finish(newestKnown()) }

    private external fun nativeReady()

    private external fun nativeLocated(status: Int, lat: Double, lon: Double)

    override fun onCreate(savedInstanceState: Bundle?) {
        tellBeforeTheFirstFrameSoThatItHasTheRightColours()
        super.onCreate(savedInstanceState)
        nativeReady()
    }

    private fun tellBeforeTheFirstFrameSoThatItHasTheRightColours() = Appearance.tellTheApp(this)

    override fun onStart() {
        super.onStart()
        Appearance.tellTheApp(this)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        Appearance.tellTheApp(this)
    }

    override fun onStop() {
        super.onStop()
        showWhatWasChangedOnTheHomeScreen()
    }

    private fun showWhatWasChangedOnTheHomeScreen() {
        Widgets.refresh(applicationContext)
    }

    override fun onDestroy() {
        stopListening()
        super.onDestroy()
    }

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

    private fun providersThatNeedNoPreciseLocationOnAndroid11(): List<String> =
        listOf("fused", LocationManager.NETWORK_PROVIDER)
            .filter { it in manager().allProviders && manager().isProviderEnabled(it) }

    private fun newestKnown(): Location? = try {
        providersThatNeedNoPreciseLocationOnAndroid11().mapNotNull { manager().getLastKnownLocation(it) }.maxByOrNull { it.time }
    } catch (_: SecurityException) {
        null
    }

    private fun find() {
        val known = newestKnown()
        if (known != null && System.currentTimeMillis() - known.time < FRESH_MS) return finish(known)
        stopListening()
        val listener = object : ListenerWithTheCallbacksThatAndroid10AndOlderCrashWithout() {
            override fun onLocationChanged(location: Location) = finish(location)
        }
        try {
            val providers = providersThatNeedNoPreciseLocationOnAndroid11()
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

        const val FOUND = 0
        const val DENIED = 1
        const val NOT_FOUND = 2
    }
}

private abstract class ListenerWithTheCallbacksThatAndroid10AndOlderCrashWithout : LocationListener {
    @Deprecated("Newer Android no longer calls it")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}

    override fun onProviderEnabled(provider: String) {}

    override fun onProviderDisabled(provider: String) {}
}
