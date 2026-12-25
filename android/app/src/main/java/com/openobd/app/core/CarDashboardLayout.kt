package com.openobd.app.core

import org.json.JSONArray
import org.json.JSONObject

enum class DashboardWidgetKind(val label: String) {
    SENSOR("Live Sensor"),
    TRIP_FUEL("Trip & Fuel"),
    VEHICLE_HEALTH("Vehicle Health"),
    QUICK_ACTIONS("Quick Actions"),
}

enum class DashboardWidgetStyle(val label: String) {
    DIGITAL_BAR("Digital + Bar"),
    ARC_GAUGE("Arc Gauge"),
    SPARKLINE("Sparkline"),
}

data class DashboardWidgetSlot(
    val kind: DashboardWidgetKind = DashboardWidgetKind.SENSOR,
    val pid: Int = 0x05,
    val style: DashboardWidgetStyle = DashboardWidgetStyle.DIGITAL_BAR,
)

data class CarDashboardLayout(
    val presetId: String,
    val heroLeftPid: Int,
    val heroRightPid: Int,
    val slots: List<DashboardWidgetSlot>,
) {
    fun normalized(): CarDashboardLayout {
        val defaultSlots = DashboardPreset.DAILY_DRIVER.layout.slots
        val fixedSlots = if (slots.size == SLOT_COUNT) {
            slots
        } else {
            List(SLOT_COUNT) { idx -> slots.getOrElse(idx) { defaultSlots[idx] } }
        }
        return copy(slots = fixedSlots)
    }

    companion object {
        const val SLOT_COUNT = 6
        const val CUSTOM_PRESET_ID = "custom"
    }
}

enum class DashboardPreset(
    val id: String,
    val label: String,
    val layout: CarDashboardLayout,
) {
    DAILY_DRIVER(
        id = "daily",
        label = "Daily Driver",
        layout = CarDashboardLayout(
            presetId = "daily",
            heroLeftPid = 0x0D, // Speed
            heroRightPid = 0x0C, // RPM
            slots = listOf(
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x05, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x42, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.TRIP_FUEL),
                DashboardWidgetSlot(DashboardWidgetKind.VEHICLE_HEALTH),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x0B, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.QUICK_ACTIONS),
            ),
        ),
    ),
    SPORT_PERFORMANCE(
        id = "sport",
        label = "Sport / Performance",
        layout = CarDashboardLayout(
            presetId = "sport",
            heroLeftPid = 0x0C, // RPM
            heroRightPid = 0x0D, // Speed
            slots = listOf(
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x0B, DashboardWidgetStyle.ARC_GAUGE),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x11, DashboardWidgetStyle.SPARKLINE),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x0E, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x04, DashboardWidgetStyle.ARC_GAUGE),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x0F, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x05, DashboardWidgetStyle.DIGITAL_BAR),
            ),
        ),
    ),
    HEALTH_TEMPS(
        id = "health",
        label = "Health & Temps",
        layout = CarDashboardLayout(
            presetId = "health",
            heroLeftPid = 0x05, // Coolant
            heroRightPid = 0x42, // Battery
            slots = listOf(
                DashboardWidgetSlot(DashboardWidgetKind.VEHICLE_HEALTH),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x06, DashboardWidgetStyle.SPARKLINE),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x07, DashboardWidgetStyle.SPARKLINE),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x0F, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x04, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.TRIP_FUEL),
            ),
        ),
    ),
    MINIMAL_SPLIT(
        id = "minimal",
        label = "Minimal Split-Screen",
        layout = CarDashboardLayout(
            presetId = "minimal",
            heroLeftPid = 0x0D, // Speed
            heroRightPid = 0x0C, // RPM
            slots = listOf(
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x05, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x42, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.VEHICLE_HEALTH),
                DashboardWidgetSlot(DashboardWidgetKind.TRIP_FUEL),
                DashboardWidgetSlot(DashboardWidgetKind.SENSOR, 0x11, DashboardWidgetStyle.DIGITAL_BAR),
                DashboardWidgetSlot(DashboardWidgetKind.QUICK_ACTIONS),
            ),
        ),
    ),
}

fun CarDashboardLayout.toJsonString(): String {
    val norm = normalized()
    val slotsArr = JSONArray()
    norm.slots.forEach { slot ->
        slotsArr.put(
            JSONObject().apply {
                put("kind", slot.kind.name)
                put("pid", slot.pid)
                put("style", slot.style.name)
            },
        )
    }
    return JSONObject().apply {
        put("presetId", norm.presetId)
        put("heroLeftPid", norm.heroLeftPid)
        put("heroRightPid", norm.heroRightPid)
        put("slots", slotsArr)
    }.toString()
}

fun parseCarDashboardLayout(raw: String?): CarDashboardLayout {
    val fallback = DashboardPreset.DAILY_DRIVER.layout
    if (raw.isNullOrBlank()) return fallback
    return runCatching {
        val obj = JSONObject(raw)
        val presetId = obj.optString("presetId", fallback.presetId)
        val heroLeftPid = obj.optInt("heroLeftPid", fallback.heroLeftPid)
        val heroRightPid = obj.optInt("heroRightPid", fallback.heroRightPid)
        val slotsArr = obj.optJSONArray("slots") ?: JSONArray()
        val parsedSlots = buildList {
            for (i in 0 until slotsArr.length()) {
                val s = slotsArr.optJSONObject(i) ?: continue
                val kind = runCatching {
                    DashboardWidgetKind.valueOf(s.optString("kind", DashboardWidgetKind.SENSOR.name))
                }.getOrDefault(DashboardWidgetKind.SENSOR)
                val pid = s.optInt("pid", fallback.slots.getOrElse(i) { DashboardWidgetSlot() }.pid)
                val style = runCatching {
                    DashboardWidgetStyle.valueOf(s.optString("style", DashboardWidgetStyle.DIGITAL_BAR.name))
                }.getOrDefault(DashboardWidgetStyle.DIGITAL_BAR)
                add(DashboardWidgetSlot(kind = kind, pid = pid, style = style))
            }
        }
        CarDashboardLayout(
            presetId = presetId,
            heroLeftPid = heroLeftPid,
            heroRightPid = heroRightPid,
            slots = parsedSlots,
        ).normalized()
    }.getOrDefault(fallback)
}
