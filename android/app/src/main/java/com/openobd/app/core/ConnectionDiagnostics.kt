package com.openobd.app.core

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID

enum class DiagLevel { PENDING, RUNNING, OK, WARN, FAIL, SKIPPED }

data class DiagStep(
    val id: String,
    val title: String,
    val level: DiagLevel = DiagLevel.PENDING,
    val detail: String = "",
    val hint: String? = null,
)

data class DiagSnapshot(
    val steps: List<DiagStep>,
    val log: List<String>,
    val running: Boolean,
    val verdict: String? = null,
)

/**
 * Step-by-step Bluetooth Classic (ELM327) connection diagnostics. Talks to the adapter directly
 * (independent of the engine) so we can see exactly where the chain breaks: phone -> adapter
 * (RFCOMM) -> ELM327 chip -> vehicle bus -> ECU.
 */
class ConnectionDiagnostics(private val context: Context) {

    private val steps = linkedMapOf<String, DiagStep>()
    private val log = mutableListOf<String>()
    private var verdict: String? = null
    private var onUpdate: (DiagSnapshot) -> Unit = {}
    private val t0 = SystemClock.elapsedRealtime()

    private var socket: BluetoothSocket? = null
    private var input: InputStream? = null
    private var output: OutputStream? = null

    private fun emit(running: Boolean) =
        onUpdate(DiagSnapshot(steps.values.toList(), log.toList(), running, verdict))

    private fun l(msg: String) {
        log += "[+%5dms] %s".format(SystemClock.elapsedRealtime() - t0, msg)
        emit(true)
    }

    private fun set(id: String, level: DiagLevel, detail: String = "", hint: String? = null) {
        val cur = steps.getValue(id)
        steps[id] = cur.copy(level = level, detail = detail, hint = hint)
        l("${cur.title}: $level ${detail.take(200)}")
    }

    @SuppressLint("MissingPermission")
    suspend fun run(address: String, onUpdate: (DiagSnapshot) -> Unit) = withContext(Dispatchers.IO) {
        this@ConnectionDiagnostics.onUpdate = onUpdate
        listOf(
            "perm" to "Bluetooth permissions",
            "adapter" to "Phone Bluetooth adapter",
            "bond" to "Adapter pairing",
            "rfcomm" to "Connect to adapter (RFCOMM)",
            "elm" to "ELM327 chip responds",
            "volt" to "Vehicle battery voltage",
            "proto" to "Vehicle protocol / ECU handshake",
            "pids" to "ECU data request",
        ).forEach { (id, title) -> steps[id] = DiagStep(id, title) }
        l("Device: ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        l("Target address: $address")
        emit(true)
        try {
            runChain(address)
        } catch (t: Throwable) {
            l("Unexpected error: ${t::class.simpleName}: ${t.message}")
        } finally {
            close()
            emit(false)
        }
    }

    @SuppressLint("MissingPermission")
    private suspend fun runChain(rawAddress: String) {
        val address = rawAddress.trim().uppercase()

        // 1. Permissions
        set("perm", DiagLevel.RUNNING)
        val needed = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            listOf(Manifest.permission.BLUETOOTH_CONNECT, Manifest.permission.BLUETOOTH_SCAN)
        } else {
            listOf(Manifest.permission.ACCESS_FINE_LOCATION)
        }
        val missing = needed.filter {
            ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isNotEmpty()) {
            set("perm", DiagLevel.FAIL, "Missing: ${missing.joinToString { it.substringAfterLast('.') }}",
                "Grant Nearby devices permission in Android Settings > Apps > OpenOBD > Permissions.")
            skipRest("adapter", "Needs permissions")
            return finish("Bluetooth permission missing - the app is not allowed to talk to the adapter.")
        }
        set("perm", DiagLevel.OK, "Granted")

        // 2. Adapter
        set("adapter", DiagLevel.RUNNING)
        val adapter: BluetoothAdapter? =
            (context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
        if (adapter == null || !adapter.isEnabled) {
            set("adapter", DiagLevel.FAIL, if (adapter == null) "No Bluetooth hardware" else "Bluetooth is OFF",
                "Turn Bluetooth on and retry.")
            skipRest("bond", "Needs Bluetooth")
            return finish("Phone Bluetooth is off or unavailable.")
        }
        set("adapter", DiagLevel.OK, "Enabled")

        // 3. Bond
        set("bond", DiagLevel.RUNNING)
        if (!BluetoothAdapter.checkBluetoothAddress(address)) {
            set("bond", DiagLevel.FAIL, "Invalid MAC address '$address'", "Pick the adapter from the paired list.")
            skipRest("rfcomm", "Invalid address")
            return finish("The saved adapter address is not a valid Bluetooth MAC.")
        }
        val device: BluetoothDevice = adapter.getRemoteDevice(address)
        val bondName = when (device.bondState) {
            BluetoothDevice.BOND_BONDED -> "Paired"
            BluetoothDevice.BOND_BONDING -> "Pairing in progress"
            else -> "NOT paired"
        }
        l("Device name='${device.name}' type=${device.type} bond=$bondName")
        if (device.bondState != BluetoothDevice.BOND_BONDED) {
            set("bond", DiagLevel.WARN, "${device.name ?: address}: $bondName",
                "Pair the adapter in Android Bluetooth settings first (PIN usually 1234 or 0000).")
        } else {
            set("bond", DiagLevel.OK, "${device.name ?: address}: $bondName")
        }
        if (device.type == BluetoothDevice.DEVICE_TYPE_LE) {
            l("Device is BLE-only - Classic RFCOMM will fail; use the BLE connect option.")
        }

        // 4. RFCOMM
        set("rfcomm", DiagLevel.RUNNING)
        runCatching { adapter.cancelDiscovery() }
        val sock = openSocket(device)
        if (sock == null) {
            set("rfcomm", DiagLevel.FAIL, "All socket strategies failed",
                "Adapter may be connected to another phone/app, out of range, or BLE-only. Unplug and replug it, close other OBD apps.")
            skipRest("elm", "No link to adapter")
            return finish("Phone cannot open a link to the adapter itself. This is a Bluetooth problem, not an ECU problem.")
        }
        socket = sock
        input = sock.inputStream
        output = sock.outputStream
        set("rfcomm", DiagLevel.OK, "Linked in ${sock.connectionType()}")

        // 5. ELM chip
        set("elm", DiagLevel.RUNNING)
        drain()
        var atz = send("ATZ", 4000)
        if (atz.isBlank()) atz = send("ATZ", 6000)
        if (!atz.uppercase().contains("ELM") && !atz.contains("OK", true)) {
            val retry = send("ATI", 2500)
            if (!retry.uppercase().contains("ELM")) {
                set("elm", DiagLevel.FAIL, "No valid reply (got: '${atz.clean()}')",
                    "Adapter is connected but silent. Try another RFCOMM channel/different adapter, or it may be a bad clone.")
                skipRest("volt", "Adapter not answering")
                return finish("Bluetooth link works, but the ELM327 chip is not answering AT commands.")
            }
            atz = retry
        }
        send("ATE0", 1500); send("ATL0", 1500); send("ATS0", 1500); send("ATH0", 1500)
        val ver = send("ATI", 1500).clean()
        set("elm", DiagLevel.OK, "ID: $ver")
        if (ver.contains("v2.", true) && !ver.contains("v2.1")) {
            l("Note: firmware v2.x clone detected; many clones are flaky with auto protocol.")
        }

        // 6. Voltage
        set("volt", DiagLevel.RUNNING)
        val rv = send("ATRV", 2000).clean()
        val volts = Regex("(\\d+(\\.\\d+)?)\\s*V", RegexOption.IGNORE_CASE).find(rv)?.groupValues?.get(1)?.toDoubleOrNull()
        when {
            volts == null -> set("volt", DiagLevel.WARN, "Unreadable ('$rv')")
            volts < 9.0 -> set("volt", DiagLevel.FAIL, "%.1f V".format(volts),
                "Adapter sees ~0 V on the OBD pin: car ignition is OFF or the adapter is not seated/has no power from pin 16.")
            volts < 11.5 -> set("volt", DiagLevel.WARN, "%.1f V".format(volts),
                "Low voltage. Turn ignition ON (engine running is best). Weak battery can cause ECU init failures.")
            else -> set("volt", DiagLevel.OK, "%.1f V".format(volts))
        }

        // 7. Protocol / ECU handshake
        set("proto", DiagLevel.RUNNING)
        var foundProto: String? = null
        var firstReply = ""
        send("ATAT1", 1000)
        send("ATST FF", 1000) // max ECU timeout (~1s)
        // Auto first, then explicit protocols.
        val attempts = listOf("0" to "Auto") + (6 downTo 1).map { it.toString() to PROTOCOLS[it].orEmpty() } +
            listOf("7" to PROTOCOLS[7].orEmpty(), "8" to PROTOCOLS[8].orEmpty(), "9" to PROTOCOLS[9].orEmpty())
        for ((num, label) in attempts) {
            l("Trying protocol $num ($label)")
            send("ATSP$num", 2000)
            val reply = send("0100", 15000)
            val up = reply.uppercase()
            val ok = up.contains("41 00") || up.replace(" ", "").contains("4100")
            if (ok) {
                foundProto = num
                firstReply = reply.clean()
                break
            }
            explain(up)?.let { l("-> $it") }
            // Clean state between tries.
            send("ATPC", 1000)
        }
        if (foundProto == null) {
            val dp = send("ATDP", 1500).clean()
            set("proto", DiagLevel.FAIL, "ECU never answered 0100 on any protocol (ATDP: $dp)",
                "1) Ignition ON (key position II) 2) Re-seat adapter 3) Some cars wake the bus only with engine running 4) Check fuse for the OBD socket (cigarette lighter fuse is common) 5) Try a different adapter - cheap clones often fail the ECU handshake.")
            skipRest("pids", "No ECU")
            return finish(
                if (volts != null && volts < 9.0)
                    "Adapter is fine but has no power from the car: ignition off or socket/fuse problem."
                else
                    "Adapter works, but no ECU replies on any protocol. This is the 'looping on ECU' case: check ignition, fuse, and adapter quality.",
            )
        }
        val dp = send("ATDPN", 1500).clean()
        set("proto", DiagLevel.OK, "Protocol $foundProto ${PROTOCOLS[foundProto.toInt()] ?: "Auto"} ($dp)")
        l("0100 reply: $firstReply")

        // 8. Data
        set("pids", DiagLevel.RUNNING)
        val rpm = send("010C", 5000).clean()
        val temp = send("0105", 5000).clean()
        val vin = send("0902", 8000).clean()
        val good = listOf(rpm, temp).count { it.replace(" ", "").contains("41") }
        when {
            good == 2 -> set("pids", DiagLevel.OK, "RPM: $rpm | Coolant: $temp")
            good == 1 -> set("pids", DiagLevel.WARN, "Partial: RPM '$rpm', Coolant '$temp'",
                "ECU answers some PIDs only. Polling may stall on unsupported ones.")
            else -> set("pids", DiagLevel.WARN, "RPM '$rpm', Coolant '$temp'")
        }
        l("VIN raw: $vin")
        finish(
            "Everything works in diagnostics (protocol $foundProto). If the app still loops, the engine's init sequence " +
                "is likely using a protocol/timeouts incompatible with your adapter - send the log below.",
        )
    }

    private fun finish(text: String) {
        verdict = text
        l("VERDICT: $text")
    }

    private fun skipRest(from: String, reason: String) {
        var started = false
        for ((id, s) in steps.toMap()) {
            if (id == from) started = true
            if (started && s.level == DiagLevel.PENDING) steps[id] = s.copy(level = DiagLevel.SKIPPED, detail = reason)
        }
        emit(true)
    }

    @SuppressLint("MissingPermission")
    private suspend fun openSocket(device: BluetoothDevice): BluetoothSocket? {
        val strategies = listOf<Pair<String, () -> BluetoothSocket>>(
            "secure SPP" to { device.createRfcommSocketToServiceRecord(SPP) },
            "insecure SPP" to { device.createInsecureRfcommSocketToServiceRecord(SPP) },
            "reflection channel 1" to {
                device.javaClass.getMethod("createRfcommSocket", Int::class.javaPrimitiveType)
                    .invoke(device, 1) as BluetoothSocket
            },
        )
        for ((name, make) in strategies) {
            for (attempt in 1..2) {
                val started = SystemClock.elapsedRealtime()
                try {
                    l("RFCOMM $name attempt $attempt")
                    val s = make()
                    s.connect()
                    l("RFCOMM $name connected in ${SystemClock.elapsedRealtime() - started}ms")
                    lastStrategy = name
                    return s
                } catch (t: Throwable) {
                    l("RFCOMM $name failed after ${SystemClock.elapsedRealtime() - started}ms: ${t.message}")
                    delay(500)
                }
            }
        }
        return null
    }

    private var lastStrategy = ""
    private fun BluetoothSocket.connectionType() = lastStrategy

    private fun drain() {
        val inp = input ?: return
        runCatching { while (inp.available() > 0) inp.read() }
    }

    /** Send an AT/OBD command and read until the '>' prompt or timeout. */
    private suspend fun send(cmd: String, timeoutMs: Long): String {
        val out = output ?: return ""
        val inp = input ?: return ""
        return try {
            drain()
            l("TX> $cmd")
            out.write("$cmd\r".toByteArray(Charsets.US_ASCII))
            out.flush()
            val sb = StringBuilder()
            val start = SystemClock.elapsedRealtime()
            val buf = ByteArray(256)
            while (SystemClock.elapsedRealtime() - start < timeoutMs) {
                val avail = inp.available()
                if (avail > 0) {
                    val n = inp.read(buf, 0, minOf(avail, buf.size))
                    if (n > 0) sb.append(String(buf, 0, n, Charsets.US_ASCII))
                    if (sb.contains('>')) break
                } else {
                    delay(25)
                }
            }
            val res = sb.toString()
            val elapsed = SystemClock.elapsedRealtime() - start
            l("RX< ${res.clean().ifEmpty { "(nothing, timeout ${timeoutMs}ms)" }} [${elapsed}ms${if (res.contains('>')) "" else ", no prompt"}]")
            res
        } catch (t: Throwable) {
            l("I/O error on '$cmd': ${t.message}")
            ""
        }
    }

    private fun String.clean() = replace("\r", " ").replace("\n", " ").replace(">", "").replace(Regex("\\s+"), " ").trim()

    private fun explain(up: String): String? = when {
        "UNABLE TO CONNECT" in up -> "Adapter could not talk to the ECU on this protocol (ignition off or wrong protocol)."
        "BUS INIT" in up -> "K-line init failed (BUS INIT: ERROR) - wrong protocol, or ECU not awake."
        "CAN ERROR" in up -> "CAN bus error - wiring, wrong baud, or ignition off."
        "BUS BUSY" in up -> "Bus busy - ECU not idle; try engine off/on."
        "NO DATA" in up -> "Link OK but ECU gave no data (PID unsupported or ECU asleep)."
        "SEARCHING" in up -> "Adapter is searching protocols."
        "STOPPED" in up -> "Command interrupted."
        "?" in up -> "Adapter did not understand the command (clone limitation)."
        up.isBlank() -> "Silence / timeout."
        else -> null
    }

    private fun close() {
        runCatching { input?.close() }
        runCatching { output?.close() }
        runCatching { socket?.close() }
        input = null; output = null; socket = null
    }

    companion object {
        private val SPP: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
        private val PROTOCOLS = mapOf(
            1 to "SAE J1850 PWM", 2 to "SAE J1850 VPW", 3 to "ISO 9141-2", 4 to "ISO 14230 KWP slow",
            5 to "ISO 14230 KWP fast", 6 to "CAN 11/500", 7 to "CAN 29/500", 8 to "CAN 11/250", 9 to "CAN 29/250",
        )

        fun report(snapshot: DiagSnapshot): String = buildString {
            appendLine("OpenOBD connection diagnostics")
            snapshot.steps.forEach { appendLine("[${it.level}] ${it.title}: ${it.detail}") }
            snapshot.verdict?.let { appendLine("Verdict: $it") }
            appendLine("--- log ---")
            snapshot.log.forEach { appendLine(it) }
        }
    }
}
