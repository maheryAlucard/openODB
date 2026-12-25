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
import java.util.Locale
import java.util.UUID

enum class DiagLevel { PENDING, RUNNING, OK, WARN, FAIL, SKIPPED }

enum class FaultDomain(val label: String) {
    NONE("All Systems Healthy"),
    PHONE_OR_LINK("Phone / Bluetooth Link"),
    ADAPTER("OBD Adapter Fault"),
    ELECTRICAL("Vehicle Electrical / Wiring"),
    ECU_OR_GATEWAY("ECU / Gateway / Protocol"),
}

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
    val faultDomain: FaultDomain? = null,
)

private data class SniffResult(
    val protocolNum: String,
    val label: String,
    val frameCount: Int,
    val errorToken: String?,
)

/**
 * Step-by-step Bluetooth Classic (ELM327) connection diagnostics isolating failures across:
 * phone -> Bluetooth RFCOMM -> adapter chip/clone -> OBD power/wiring -> CAN bus/ECU.
 */
class ConnectionDiagnostics(private val context: Context) {

    private val steps = linkedMapOf<String, DiagStep>()
    private val log = mutableListOf<String>()
    private var verdict: String? = null
    private var faultDomain: FaultDomain? = null
    private var onUpdate: (DiagSnapshot) -> Unit = {}
    private val t0 = SystemClock.elapsedRealtime()

    private var socket: BluetoothSocket? = null
    private var input: InputStream? = null
    private var output: OutputStream? = null

    private fun emit(running: Boolean) =
        onUpdate(DiagSnapshot(steps.values.toList(), log.toList(), running, verdict, faultDomain))

    private fun l(msg: String) {
        log += "[+%5dms] %s".format(Locale.US, SystemClock.elapsedRealtime() - t0, msg)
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
            "clone" to "Adapter self-test & clone check",
            "volt" to "Vehicle battery & power stability",
            "proto" to "Vehicle protocol & ECU handshake",
            "bus" to "Passive CAN bus activity sniff",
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
        val address = rawAddress.trim().uppercase(Locale.US)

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
            set(
                "perm",
                DiagLevel.FAIL,
                "Missing: ${missing.joinToString { it.substringAfterLast('.') }}",
                "Grant Nearby devices permission in Android Settings > Apps > OpenOBD > Permissions.",
            )
            skipRest("adapter", "Needs permissions")
            return finish(
                "Bluetooth permission missing — the app is not allowed to talk to the adapter.",
                FaultDomain.PHONE_OR_LINK,
            )
        }
        set("perm", DiagLevel.OK, "Granted")

        // 2. Adapter
        set("adapter", DiagLevel.RUNNING)
        val adapter: BluetoothAdapter? =
            (context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
        if (adapter == null || !adapter.isEnabled) {
            set(
                "adapter",
                DiagLevel.FAIL,
                if (adapter == null) "No Bluetooth hardware" else "Bluetooth is OFF",
                "Turn Bluetooth on and retry.",
            )
            skipRest("bond", "Needs Bluetooth")
            return finish("Phone Bluetooth is off or unavailable.", FaultDomain.PHONE_OR_LINK)
        }
        set("adapter", DiagLevel.OK, "Enabled")

        // 3. Bond
        set("bond", DiagLevel.RUNNING)
        if (!BluetoothAdapter.checkBluetoothAddress(address)) {
            set(
                "bond",
                DiagLevel.FAIL,
                "Invalid MAC address '$address'",
                "Pick the adapter from the paired list.",
            )
            skipRest("rfcomm", "Invalid address")
            return finish(
                "The saved adapter address is not a valid Bluetooth MAC.",
                FaultDomain.PHONE_OR_LINK,
            )
        }
        val device: BluetoothDevice = adapter.getRemoteDevice(address)
        val bondName = when (device.bondState) {
            BluetoothDevice.BOND_BONDED -> "Paired"
            BluetoothDevice.BOND_BONDING -> "Pairing in progress"
            else -> "NOT paired"
        }
        l("Device name='${device.name}' type=${device.type} bond=$bondName")
        if (device.bondState != BluetoothDevice.BOND_BONDED) {
            set(
                "bond",
                DiagLevel.WARN,
                "${device.name ?: address}: $bondName",
                "Pair the adapter in Android Bluetooth settings first (PIN usually 1234 or 0000).",
            )
        } else {
            set("bond", DiagLevel.OK, "${device.name ?: address}: $bondName")
        }
        if (device.type == BluetoothDevice.DEVICE_TYPE_LE) {
            l("Device is BLE-only — Classic RFCOMM will fail; use the BLE connect option.")
        }

        // 4. RFCOMM
        set("rfcomm", DiagLevel.RUNNING)
        runCatching { adapter.cancelDiscovery() }
        val sock = openSocket(device)
        if (sock == null) {
            set(
                "rfcomm",
                DiagLevel.FAIL,
                "All socket strategies failed",
                "Adapter may be connected to another phone/app, out of range, or BLE-only. Unplug and replug it, close other OBD apps.",
            )
            skipRest("elm", "No link to adapter")
            return finish(
                "Phone cannot open a link to the adapter itself. This is a Bluetooth link problem, not an ECU problem.",
                FaultDomain.PHONE_OR_LINK,
            )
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
        if (!atz.uppercase(Locale.US).contains("ELM") && !atz.contains("OK", true)) {
            val retry = send("ATI", 2500)
            if (!retry.uppercase(Locale.US).contains("ELM")) {
                set(
                    "elm",
                    DiagLevel.FAIL,
                    "No valid reply (got: '${atz.clean()}')",
                    "Bluetooth connected, but the ELM327 chip is unresponsive. Replace or power-cycle the adapter.",
                )
                skipRest("clone", "Adapter not answering")
                return finish(
                    "Bluetooth link works, but the ELM327 chip is not answering AT commands.",
                    FaultDomain.ADAPTER,
                )
            }
        }
        send("ATE0", 1500)
        send("ATL0", 1500)
        send("ATS0", 1500)
        send("ATH0", 1500)
        val ver = send("ATI", 1500).clean()
        set("elm", DiagLevel.OK, "ID: $ver")

        // 6. Adapter self-test & clone compliance check
        set("clone", DiagLevel.RUNNING)
        val sti = send("STI", 1200).clean()
        val stiUp = sti.uppercase(Locale.US)
        val isStn = stiUp.contains("STN") || stiUp.contains("OBDLINK")
        val atDesc = send("AT@1", 1200).clean()
        l("AT@1: $atDesc")
        val probeCmds = listOf("ATAL", "ATCAF1", "ATSH 7DF")
        val rejected = mutableListOf<String>()
        for (cmd in probeCmds) {
            val reply = send(cmd, 1200).clean()
            if (reply.isBlank() || reply.contains('?')) {
                rejected += cmd
            }
        }
        val isDefectiveClone = !isStn && rejected.isNotEmpty()
        when {
            isStn -> set("clone", DiagLevel.OK, "Genuine STN/OBDLink hardware ($sti)")
            rejected.isEmpty() -> set("clone", DiagLevel.OK, "Standard ELM327 command set passed ($ver)")
            else -> set(
                "clone",
                DiagLevel.WARN,
                "Clone/limited firmware (rejected: ${rejected.joinToString()})",
                "Cheap ELM327 v2.1 clones often lack full CAN/AT support and fail ECU handshakes. Test with a genuine OBDLink/STN or v1.5 PIC18F25K80 adapter.",
            )
        }

        // 7. Vehicle battery & 3-sample power stability
        set("volt", DiagLevel.RUNNING)
        val voltageSamples = mutableListOf<Double>()
        var lastRawRv = ""
        repeat(3) { idx ->
            val rv = send("ATRV", 1500).clean()
            lastRawRv = rv
            val parsed = Regex("(\\d+(\\.\\d+)?)\\s*V", RegexOption.IGNORE_CASE)
                .find(rv)?.groupValues?.get(1)?.toDoubleOrNull()
            if (parsed != null) voltageSamples += parsed
            if (idx < 2) delay(150)
        }
        val avgV = if (voltageSamples.isNotEmpty()) voltageSamples.average() else null
        val minV = voltageSamples.minOrNull()
        val maxV = voltageSamples.maxOrNull()
        val spread = if (minV != null && maxV != null) maxV - minV else 0.0
        when {
            avgV == null -> set("volt", DiagLevel.WARN, "Unreadable ('$lastRawRv')")
            avgV < 9.0 -> set(
                "volt",
                DiagLevel.FAIL,
                String.format(Locale.US, "%.1f V — No 12V on OBD pin 16", avgV),
                "Check OBD/cigarette-lighter fuse, verify adapter is fully seated, and check pin 16 (+12V) vs pins 4/5 (ground) with a multimeter.",
            )
            spread >= 1.0 -> set(
                "volt",
                DiagLevel.WARN,
                String.format(Locale.US, "Unstable power (%.1f–%.1f V, Δ%.1f V)", minV, maxV, spread),
                "Voltage fluctuated across 3 reads — inspect for a loose OBD socket, bent pins, or intermittent ground/pin 16.",
            )
            avgV > 15.5 -> set(
                "volt",
                DiagLevel.WARN,
                String.format(Locale.US, "%.1f V (overvoltage)", avgV),
                "Charging voltage is dangerously high (>15.5 V). Inspect alternator voltage regulator before diagnosing ECU.",
            )
            avgV < 11.5 -> set(
                "volt",
                DiagLevel.WARN,
                String.format(Locale.US, "%.1f V (low battery)", avgV),
                "Low battery can cause ECU init failures. Charge battery or start engine.",
            )
            avgV >= 13.2 -> set(
                "volt",
                DiagLevel.OK,
                String.format(Locale.US, "%.1f V (engine running / charging)", avgV),
            )
            else -> set(
                "volt",
                DiagLevel.OK,
                String.format(Locale.US, "%.1f V (ignition KOEO / battery only)", avgV),
            )
        }

        // 8. Protocol / ECU handshake with ATH1 multi-ECU header detection
        set("proto", DiagLevel.RUNNING)
        var foundProto: String? = null
        var firstReply = ""
        var respondingEcus: List<String> = emptyList()
        var sawBusError = false
        send("ATH1", 1000)
        send("ATAT1", 1000)
        send("ATST FF", 1000)
        val attempts = listOf("0" to "Auto") +
            (6 downTo 1).map { it.toString() to PROTOCOLS[it].orEmpty() } +
            listOf("7" to PROTOCOLS[7].orEmpty(), "8" to PROTOCOLS[8].orEmpty(), "9" to PROTOCOLS[9].orEmpty())

        for ((num, label) in attempts) {
            l("Trying protocol $num ($label)")
            send("ATSP$num", 2000)
            val reply = send("0100", 15000)
            val up = reply.uppercase(Locale.US)
            if (up.contains("CAN ERROR") || up.contains("FB ERROR") || up.contains("BUS ERROR") || up.contains("BUS INIT")) {
                sawBusError = true
            }
            val compact = up.replace(" ", "")
            if (compact.contains("4100")) {
                foundProto = num
                firstReply = reply.clean()
                respondingEcus = parseRespondingEcus(reply)
                break
            }
            explain(up)?.let { l("-> $it") }
            send("ATPC", 1000)
        }
        send("ATH0", 1000)

        if (foundProto == null) {
            val dp = send("ATDP", 1500).clean()
            set(
                "proto",
                DiagLevel.FAIL,
                "ECU did not answer 0100 on any protocol (ATDP: $dp)",
                "Running passive CAN sniff next to separate adapter, wiring, and ECU/gateway faults.",
            )

            // 9. Passive CAN bus sniff (ATMA)
            set("bus", DiagLevel.RUNNING)
            var sniff = sniffCanBus("6", 1200)
            if (sniff.frameCount == 0 && sniff.errorToken == null) {
                sniff = sniffCanBus("8", 1200)
            }
            send("ATH0", 1000)
            send("ATPC", 1000)

            when {
                sniff.frameCount > 0 -> {
                    val hint = if (isDefectiveClone) {
                        "Adapter sees live CAN frames, so car wiring is alive. Likely a defective clone adapter failing TX or a Security Gateway (SGW)."
                    } else {
                        "Live CAN traffic proves wiring & power are alive, yet 0100 got no reply. Likely a Security Gateway (SGW) blocking OBD, bad adapter TX transceiver, or non-standard addressing."
                    }
                    set(
                        "bus",
                        DiagLevel.WARN,
                        "Live CAN traffic seen (${sniff.frameCount} frames on ${sniff.label}), but ECU ignored 0100",
                        hint,
                    )
                    skipRest("pids", "No ECU reply")
                    val domain = if (isDefectiveClone) FaultDomain.ADAPTER else FaultDomain.ECU_OR_GATEWAY
                    val msg = if (isDefectiveClone) {
                        "Car CAN bus is active (${sniff.frameCount} frames), but this limited/clone adapter could not complete an OBD request. Try a genuine adapter."
                    } else {
                        "Car CAN bus is active (${sniff.frameCount} frames), so wiring is OK — the ECU/Security Gateway or adapter TX path is blocking 0100."
                    }
                    return finish(msg, domain)
                }
                sniff.errorToken != null -> {
                    set(
                        "bus",
                        DiagLevel.FAIL,
                        "Physical CAN bus error (${sniff.errorToken})",
                        "Multimeter check: battery OFF → expect ~60 Ω across OBD pins 6 (CAN-H) & 14 (CAN-L) (120 Ω = open, 0 Ω = short). Ignition ON → ~2.5 V on both pins.",
                    )
                    skipRest("pids", "Bus error")
                    return finish(
                        "Physical CAN bus error (${sniff.errorToken}) points to a wiring/electrical fault (short, open termination, or damaged bus transceiver).",
                        FaultDomain.ELECTRICAL,
                    )
                }
                else -> {
                    val detail = "Total bus silence (0 frames on 500k & 250k CAN)"
                    val hint = when {
                        avgV != null && avgV < 9.0 ->
                            "No 12V power on pin 16 — check OBD/cigarette-lighter fuse and socket ground (pins 4/5)."
                        else ->
                            "Ensure ignition is ON (or engine running). Multimeter check: ~60 Ω between pins 6 & 14 (battery OFF), ~2.5 V on pins 6 & 14 (ignition ON). Also verify OBD fuse."
                    }
                    set("bus", DiagLevel.FAIL, detail, hint)
                    skipRest("pids", "Bus silent")
                    return when {
                        avgV != null && avgV < 9.0 -> finish(
                            "Adapter has no 12V power from the car (pin 16). Check the OBD fuse and connector seating.",
                            FaultDomain.ELECTRICAL,
                        )
                        isDefectiveClone && !sawBusError && (avgV == null || avgV < 13.2) -> finish(
                            "No bus traffic detected and adapter failed clone self-test. Confirm ignition is ON, then test with a genuine adapter.",
                            FaultDomain.ADAPTER,
                        )
                        avgV != null && avgV >= 13.2 -> finish(
                            "Engine appears to be running (%.1f V) yet CAN bus is completely silent — likely open wiring on pins 6 & 14, wrong protocol (older K-line), or a dead OBD transceiver.".format(Locale.US, avgV),
                            FaultDomain.ELECTRICAL,
                        )
                        else -> finish(
                            "CAN bus is completely silent (0 frames). Confirm ignition is ON, check OBD fuse and pins 6/14 wiring, or try a different adapter.",
                            FaultDomain.ELECTRICAL,
                        )
                    }
                }
            }
        }

        val dp = send("ATDPN", 1500).clean()
        val protoLabel = PROTOCOLS[foundProto.toIntOrNull() ?: -1] ?: "Auto"
        val ecuSummary = if (respondingEcus.isEmpty()) "ECU responded" else "ECUs: ${respondingEcus.joinToString(", ")}"
        val hasEngineEcu = respondingEcus.any { it.startsWith("7E8") || it.contains("Engine") }
        if (respondingEcus.isNotEmpty() && !hasEngineEcu && respondingEcus.any { it.startsWith("7E") }) {
            set(
                "proto",
                DiagLevel.WARN,
                "Protocol $foundProto $protoLabel ($dp) · $ecuSummary",
                "Adapter and wiring are proven good (another module answered), but Engine ECU (7E8) is silent — check ECM power/fuse/wiring.",
            )
        } else {
            set("proto", DiagLevel.OK, "Protocol $foundProto $protoLabel ($dp) · $ecuSummary")
        }
        l("0100 reply: $firstReply")
        steps["bus"] = steps.getValue("bus").copy(level = DiagLevel.SKIPPED, detail = "Not needed (ECU answered)")
        emit(true)

        // 10. ECU Data Request
        set("pids", DiagLevel.RUNNING)
        val rpm = send("010C", 5000).clean()
        val temp = send("0105", 5000).clean()
        val vin = send("0902", 8000).clean()
        val good = listOf(rpm, temp).count { it.replace(" ", "").contains("41") }
        when {
            good == 2 -> set("pids", DiagLevel.OK, "RPM: $rpm | Coolant: $temp")
            good == 1 -> set(
                "pids",
                DiagLevel.WARN,
                "Partial: RPM '$rpm', Coolant '$temp'",
                "ECU answers some PIDs only. Polling may stall on unsupported ones.",
            )
            else -> set("pids", DiagLevel.WARN, "RPM '$rpm', Coolant '$temp'")
        }
        l("VIN raw: $vin")

        if (respondingEcus.isNotEmpty() && !hasEngineEcu && respondingEcus.any { it.startsWith("7E") }) {
            finish(
                "Adapter and vehicle bus are healthy (other modules responded), but Engine ECU (7E8) did not answer.",
                FaultDomain.ECU_OR_GATEWAY,
            )
        } else {
            finish(
                "All diagnostics passed (protocol $foundProto). If live polling still struggles, share the raw log below.",
                FaultDomain.NONE,
            )
        }
    }

    private fun parseRespondingEcus(rawReply: String): List<String> {
        val found = linkedSetOf<String>()
        val lines = rawReply.split('\r', '\n')
        for (raw in lines) {
            val line = raw.replace(" ", "").replace(">", "").trim().uppercase(Locale.US)
            if (line.length < 7) continue
            when {
                line.startsWith("7E8") -> found += "7E8 (Engine/ECM)"
                line.startsWith("7E9") -> found += "7E9 (Transmission)"
                line.length >= 3 && line.startsWith("7E") && line[2] in 'A'..'F' -> {
                    found += "${line.take(3)} (Aux ECU)"
                }
                line.startsWith("18DAF1") && line.length >= 8 -> {
                    val src = line.substring(6, 8)
                    val tag = if (src == "10" || src == "00" || src == "11") "Engine/ECM" else "Module 0x$src"
                    found += "18DAF1$src ($tag)"
                }
            }
        }
        return found.toList()
    }

    private suspend fun sniffCanBus(protocolNum: String, durationMs: Long): SniffResult {
        val label = PROTOCOLS[protocolNum.toIntOrNull() ?: -1] ?: "CAN $protocolNum"
        val out = output ?: return SniffResult(protocolNum, label, 0, null)
        val inp = input ?: return SniffResult(protocolNum, label, 0, null)

        send("ATH1", 1000)
        send("ATSP$protocolNum", 1500)
        drain()
        l("TX> ATMA (passive sniff ${durationMs}ms on $label)")

        var frameCount = 0
        var errorToken: String? = null
        val sb = StringBuilder(256)
        val buf = ByteArray(256)
        try {
            out.write("ATMA\r".toByteArray(Charsets.US_ASCII))
            out.flush()
            val start = SystemClock.elapsedRealtime()
            while (SystemClock.elapsedRealtime() - start < durationMs) {
                val avail = inp.available()
                if (avail > 0) {
                    val n = inp.read(buf, 0, minOf(avail, buf.size))
                    if (n > 0) {
                        sb.append(String(buf, 0, n, Charsets.US_ASCII))
                        val up = sb.toString().uppercase(Locale.US)
                        errorToken = listOf("CAN ERROR", "FB ERROR", "BUS ERROR").firstOrNull { it in up }
                        if (errorToken != null) break

                        val candidateLines = up.split('\r', '\n')
                        frameCount = candidateLines.count { raw ->
                            val clean = raw.replace(" ", "").trim()
                            clean.length >= 5 && clean.all { it in '0'..'9' || it in 'A'..'F' }
                        }
                        if (frameCount >= 3) break
                    }
                } else {
                    delay(20)
                }
            }
        } catch (t: Throwable) {
            l("ATMA error: ${t.message}")
        } finally {
            // Abort ATMA cleanly and wait for prompt before draining.
            runCatching {
                out.write("\r".toByteArray(Charsets.US_ASCII))
                out.flush()
                val abortStart = SystemClock.elapsedRealtime()
                while (SystemClock.elapsedRealtime() - abortStart < 600) {
                    val avail = inp.available()
                    if (avail > 0) {
                        val n = inp.read(buf, 0, minOf(avail, buf.size))
                        if (n > 0 && String(buf, 0, n, Charsets.US_ASCII).contains('>')) break
                    } else {
                        delay(20)
                    }
                }
            }
            drain()
        }
        l("ATMA ($label): $frameCount frame(s), error=${errorToken ?: "none"}")
        return SniffResult(protocolNum, label, frameCount, errorToken)
    }

    private fun finish(text: String, domain: FaultDomain) {
        verdict = text
        faultDomain = domain
        l("FAULT DOMAIN: ${domain.label}")
        l("VERDICT: $text")
    }

    private fun skipRest(from: String, reason: String) {
        var started = false
        for ((id, s) in steps.toMap()) {
            if (id == from) started = true
            if (started && s.level == DiagLevel.PENDING) {
                steps[id] = s.copy(level = DiagLevel.SKIPPED, detail = reason)
            }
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
        "BUS INIT" in up -> "K-line init failed (BUS INIT: ERROR) — wrong protocol, or ECU not awake."
        "CAN ERROR" in up -> "CAN bus error — wiring, wrong baud, or ignition off."
        "FB ERROR" in up -> "Feedback error — possible short or voltage fault on the diagnostic line."
        "BUS ERROR" in up -> "Bus error — electrical fault, short, or missing termination."
        "BUS BUSY" in up -> "Bus busy — ECU not idle; try engine off/on."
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
        input = null
        output = null
        socket = null
    }

    companion object {
        private val SPP: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
        private val PROTOCOLS = mapOf(
            1 to "SAE J1850 PWM", 2 to "SAE J1850 VPW", 3 to "ISO 9141-2", 4 to "ISO 14230 KWP slow",
            5 to "ISO 14230 KWP fast", 6 to "CAN 11/500", 7 to "CAN 29/500", 8 to "CAN 11/250", 9 to "CAN 29/250",
        )

        fun report(snapshot: DiagSnapshot): String = buildString {
            appendLine("OpenOBD connection diagnostics")
            snapshot.faultDomain?.let { appendLine("Fault Domain: ${it.label}") }
            snapshot.steps.forEach { appendLine("[${it.level}] ${it.title}: ${it.detail}") }
            snapshot.verdict?.let { appendLine("Verdict: $it") }
            appendLine("--- log ---")
            snapshot.log.forEach { appendLine(it) }
        }
    }
}
