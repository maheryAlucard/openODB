package com.openobd.app.core

import android.content.Context
import com.openobd.app.model.VehicleProfileUi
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
    }
}
