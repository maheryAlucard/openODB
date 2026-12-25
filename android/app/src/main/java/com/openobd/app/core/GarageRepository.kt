package com.openobd.app.core

import android.content.Context
import com.openobd.app.model.VehicleDynamicsUi
import com.openobd.app.model.VehicleProfileUi
import com.openobd.app.model.WebhookConfigUi
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

enum class AdapterKind {
    SIMULATOR,
    WIFI,
    BT_CLASSIC,
    BLE,
    USB,
}

data class LastAdapterConfig(
    val kind: AdapterKind,
    val addressOrHost: String = "",
    val port: Int = 35000,
    val label: String,
)

/**
 * Lightweight local persistence for saved vehicles (keyed by VIN) and last-used OBD adapter.
 */
class GarageRepository(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun loadLastAdapter(): LastAdapterConfig? {
        val raw = prefs.getString(KEY_LAST_ADAPTER, null) ?: return null
        return runCatching {
            val obj = JSONObject(raw)
            LastAdapterConfig(
                kind = AdapterKind.valueOf(obj.getString("kind")),
                addressOrHost = obj.optString("addressOrHost", ""),
                port = obj.optInt("port", 35000),
                label = obj.getString("label"),
            )
        }.getOrNull()
    }

    fun saveLastAdapter(config: LastAdapterConfig) {
        val obj = JSONObject().apply {
            put("kind", config.kind.name)
            put("addressOrHost", config.addressOrHost)
            put("port", config.port)
            put("label", config.label)
        }
        prefs.edit().putString(KEY_LAST_ADAPTER, obj.toString()).apply()
    }

    fun loadVehicles(): List<VehicleProfileUi> {
        val raw = prefs.getString(KEY_VEHICLES, null) ?: return defaultVehicles()
        return runCatching {
            val arr = JSONArray(raw)
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    add(
                        VehicleProfileUi(
                            vin = o.getString("vin"),
                            label = o.getString("label"),
                            adapterName = o.optString("adapterName", "Unknown Adapter"),
                            lastConnected = o.optString("lastConnected", "Recently"),
                        ),
                    )
                }
            }.ifEmpty { defaultVehicles() }
        }.getOrDefault(defaultVehicles())
    }

    fun upsertVehicle(vin: String, adapterName: String): List<VehicleProfileUi> {
        if (vin.isBlank() || vin == "UNKNOWN") return loadVehicles()
        val nowLabel = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US).format(Date())
        val existing = loadVehicles().toMutableList()
        val idx = existing.indexOfFirst { it.vin == vin }
        if (idx >= 0) {
            existing[idx] = existing[idx].copy(
                adapterName = adapterName,
                lastConnected = nowLabel,
            )
        } else {
            existing.add(
                0,
                VehicleProfileUi(
                    vin = vin,
                    label = "Vehicle ${vin.takeLast(6)}",
                    adapterName = adapterName,
                    lastConnected = nowLabel,
                ),
            )
        }
        saveVehicles(existing)
        return existing
    }

    fun renameVehicle(vin: String, newLabel: String): List<VehicleProfileUi> {
        val trimmed = newLabel.trim()
        if (trimmed.isEmpty()) return loadVehicles()
        val updated = loadVehicles().map { v ->
            if (v.vin == vin) v.copy(label = trimmed) else v
        }
        saveVehicles(updated)
        return updated
    }

    private fun saveVehicles(list: List<VehicleProfileUi>) {
        val arr = JSONArray()
        for (v in list) {
            arr.put(
                JSONObject().apply {
                    put("vin", v.vin)
                    put("label", v.label)
                    put("adapterName", v.adapterName)
                    put("lastConnected", v.lastConnected)
                },
            )
        }
        prefs.edit().putString(KEY_VEHICLES, arr.toString()).apply()
    }

    fun loadRecentSearches(): List<String> = loadStringList(KEY_RECENT_SEARCHES)

    fun addRecentSearch(query: String): List<String> {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return loadRecentSearches()
        val updated = buildList {
            add(trimmed)
            loadRecentSearches()
                .filterNot { it.equals(trimmed, ignoreCase = true) }
                .take(MAX_RECENT_SEARCHES - 1)
                .forEach(::add)
        }
        saveStringList(KEY_RECENT_SEARCHES, updated)
        return updated
    }

    fun loadPinnedShortcuts(): List<String> = loadStringList(KEY_PINNED_SHORTCUTS)

    fun togglePinnedShortcut(label: String): List<String> {
        val trimmed = label.trim()
        if (trimmed.isEmpty()) return loadPinnedShortcuts()
        val current = loadPinnedShortcuts()
        val exists = current.any { it.equals(trimmed, ignoreCase = true) }
        val updated = if (exists) {
            current.filterNot { it.equals(trimmed, ignoreCase = true) }
        } else {
            listOf(trimmed) + current
        }
        saveStringList(KEY_PINNED_SHORTCUTS, updated)
        return updated
    }

    fun loadWebhookConfig(): WebhookConfigUi {
        val raw = prefs.getString(KEY_WEBHOOK_CONFIG, null) ?: return WebhookConfigUi()
        return runCatching {
            val obj = JSONObject(raw)
            WebhookConfigUi(
                enabled = obj.optBoolean("enabled", false),
                url = obj.optString("url", ""),
                bearerToken = obj.optString("bearerToken", ""),
            )
        }.getOrDefault(WebhookConfigUi())
    }

    fun saveWebhookConfig(config: WebhookConfigUi) {
        val obj = JSONObject().apply {
            put("enabled", config.enabled)
            put("url", config.url.trim())
            put("bearerToken", config.bearerToken.trim())
        }
        prefs.edit().putString(KEY_WEBHOOK_CONFIG, obj.toString()).apply()
    }

    fun loadVehicleDynamics(): VehicleDynamicsUi {
        val raw = prefs.getString(KEY_VEHICLE_DYNAMICS, null) ?: return VehicleDynamicsUi()
        return runCatching {
            val obj = JSONObject(raw)
            VehicleDynamicsUi(
                curbWeightKg = obj.optDouble("curbWeightKg", 1500.0),
                dragCoefficient = obj.optDouble("dragCoefficient", 0.30),
                frontalAreaM2 = obj.optDouble("frontalAreaM2", 2.20),
                rollingResistance = obj.optDouble("rollingResistance", 0.015),
                drivetrainLossPct = obj.optDouble("drivetrainLossPct", 15.0),
                airDensityKgM3 = obj.optDouble("airDensityKgM3", 1.225),
                wotThrottleThresholdPct = obj.optDouble("wotThrottleThresholdPct", 75.0),
            )
        }.getOrDefault(VehicleDynamicsUi())
    }

    fun saveVehicleDynamics(dynamics: VehicleDynamicsUi) {
        val obj = JSONObject().apply {
            put("curbWeightKg", dynamics.curbWeightKg)
            put("dragCoefficient", dynamics.dragCoefficient)
            put("frontalAreaM2", dynamics.frontalAreaM2)
            put("rollingResistance", dynamics.rollingResistance)
            put("drivetrainLossPct", dynamics.drivetrainLossPct)
            put("airDensityKgM3", dynamics.airDensityKgM3)
            put("wotThrottleThresholdPct", dynamics.wotThrottleThresholdPct)
        }
        prefs.edit().putString(KEY_VEHICLE_DYNAMICS, obj.toString()).apply()
    }

    private fun loadStringList(key: String): List<String> {
        val raw = prefs.getString(key, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            buildList {
                for (i in 0 until arr.length()) {
                    val value = arr.optString(i, "").trim()
                    if (value.isNotEmpty()) add(value)
                }
            }
        }.getOrDefault(emptyList())
    }

    private fun saveStringList(key: String, values: List<String>) {
        val arr = JSONArray()
        values.forEach { arr.put(it) }
        prefs.edit().putString(key, arr.toString()).apply()
    }

    private fun defaultVehicles(): List<VehicleProfileUi> = listOf(
        VehicleProfileUi(
            vin = "1HGCM82633A004352",
            label = "Daily Driver (Demo)",
            adapterName = "Virtual ECU Simulator (Rust)",
            lastConnected = "Ready offline",
        ),
    )

    companion object {
        private const val PREFS_NAME = "openobd_garage"
        private const val KEY_LAST_ADAPTER = "last_adapter"
        private const val KEY_VEHICLES = "saved_vehicles"
        private const val KEY_RECENT_SEARCHES = "recent_searches"
        private const val KEY_PINNED_SHORTCUTS = "pinned_shortcuts"
        private const val KEY_WEBHOOK_CONFIG = "webhook_config"
        private const val KEY_VEHICLE_DYNAMICS = "vehicle_dynamics_v1"
        private const val MAX_RECENT_SEARCHES = 8
    }
}
