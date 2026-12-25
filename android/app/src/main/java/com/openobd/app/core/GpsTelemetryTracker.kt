package com.openobd.app.core

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Looper
import androidx.core.content.ContextCompat
import com.openobd.app.model.GpsFixUi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Opt-in GPS speed, altitude, and route correlation using Android's platform LocationManager.
 */
class GpsTelemetryTracker {
    private val _isEnabled = MutableStateFlow(false)
    val isEnabled: StateFlow<Boolean> = _isEnabled.asStateFlow()

    private val _latestFix = MutableStateFlow<GpsFixUi?>(null)
    val latestFix: StateFlow<GpsFixUi?> = _latestFix.asStateFlow()

    private var locationManager: LocationManager? = null
    private val listener = LocationListener { location ->
        _latestFix.value = location.toUi()
    }

    @SuppressLint("MissingPermission")
    fun start(context: Context): Boolean {
        val hasFine = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.ACCESS_FINE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED
        if (!hasFine) {
            _isEnabled.value = false
            return false
        }

        val manager = context.applicationContext
            .getSystemService(Context.LOCATION_SERVICE) as? LocationManager ?: return false
        locationManager = manager

        val provider = when {
            manager.isProviderEnabled(LocationManager.GPS_PROVIDER) -> LocationManager.GPS_PROVIDER
            manager.isProviderEnabled(LocationManager.NETWORK_PROVIDER) -> LocationManager.NETWORK_PROVIDER
            else -> {
                _isEnabled.value = false
                return false
            }
        }

        runCatching {
            manager.getLastKnownLocation(provider)?.let { _latestFix.value = it.toUi() }
            manager.requestLocationUpdates(
                provider,
                MIN_UPDATE_INTERVAL_MS,
                MIN_DISTANCE_METERS,
                listener,
                Looper.getMainLooper(),
            )
            _isEnabled.value = true
        }.onFailure {
            _isEnabled.value = false
            return false
        }
        return true
    }

    fun stop() {
        runCatching { locationManager?.removeUpdates(listener) }
        _isEnabled.value = false
    }

    private fun Location.toUi(): GpsFixUi = GpsFixUi(
        latitude = latitude,
        longitude = longitude,
        altitudeM = altitude,
        speedKmh = speed * 3.6,
        accuracyM = accuracy,
        timestampMs = time,
    )

    companion object {
        private const val MIN_UPDATE_INTERVAL_MS = 1_000L
        private const val MIN_DISTANCE_METERS = 1f
    }
}
