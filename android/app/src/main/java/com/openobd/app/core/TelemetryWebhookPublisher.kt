package com.openobd.app.core

import com.openobd.app.model.GpsFixUi
import com.openobd.app.model.LiveSensorUi
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Lightweight HTTP JSON webhook publisher for Home Assistant or custom telemetry endpoints.
 */
class TelemetryWebhookPublisher {
    fun publish(
        url: String,
        bearerToken: String,
        vin: String,
        sensors: List<LiveSensorUi>,
        gps: GpsFixUi?,
    ): Result<Int> = runCatching {
        val target = url.trim()
        require(target.startsWith("http://") || target.startsWith("https://")) {
            "Webhook URL must start with http:// or https://"
        }

        val payload = JSONObject().apply {
            put("source", "openobd")
            put("vin", vin)
            put("timestampMs", System.currentTimeMillis())
            put(
                "sensors",
                JSONObject().apply {
                    sensors.forEach { s -> put(s.shortName, s.value) }
                },
            )
            if (gps != null) {
                put(
                    "gps",
                    JSONObject().apply {
                        put("lat", gps.latitude)
                        put("lon", gps.longitude)
                        put("altM", gps.altitudeM)
                        put("speedKmh", gps.speedKmh)
                        put("accuracyM", gps.accuracyM.toDouble())
                    },
                )
            }
        }

        val conn = (URL(target).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            connectTimeout = TIMEOUT_MS
            readTimeout = TIMEOUT_MS
            doOutput = true
            setRequestProperty("Content-Type", "application/json; charset=utf-8")
            val token = bearerToken.trim()
            if (token.isNotEmpty()) {
                setRequestProperty("Authorization", "Bearer $token")
            }
        }

        try {
            conn.outputStream.use { out ->
                out.write(payload.toString().toByteArray(Charsets.UTF_8))
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                error("HTTP $code")
            }
            code
        } finally {
            conn.disconnect()
        }
    }

    companion object {
        private const val TIMEOUT_MS = 3_000
    }
}
