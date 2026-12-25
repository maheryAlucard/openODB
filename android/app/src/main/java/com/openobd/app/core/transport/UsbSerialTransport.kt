package com.openobd.app.core.transport

import android.content.Context
import android.hardware.usb.UsbManager
import com.hoho.android.usbserial.driver.UsbSerialPort
import com.hoho.android.usbserial.driver.UsbSerialProber
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.nio.charset.StandardCharsets

/**
 * USB OTG Serial transport for FTDI, CH340, CP210x, and PL2303 ELM327 cables.
 */
class UsbSerialTransport(
    private val context: Context,
    override val name: String = "USB Serial Adapter",
) : ObdTransport {
    private var port: UsbSerialPort? = null
    private val commandMutex = Mutex()

    override suspend fun connect(): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            disconnect()
            val usbManager = context.getSystemService(Context.USB_SERVICE) as? UsbManager
                ?: error("USB Host service unavailable")
            val drivers = UsbSerialProber.getDefaultProber().findAllDrivers(usbManager)
            if (drivers.isEmpty()) {
                error("No supported USB serial ELM327 cable detected")
            }

            val driver = drivers.first()
            val device = driver.device
            if (!usbManager.hasPermission(device)) {
                error("USB permission not granted for ${device.productName ?: device.deviceName}")
            }

            val connection = usbManager.openDevice(device)
                ?: error("Unable to open USB device connection")
            val serialPort = driver.ports.firstOrNull()
                ?: error("USB device exposes no serial ports")
            serialPort.open(connection)

            var selectedBaud = BAUD_RATES.first()
            for (baud in BAUD_RATES) {
                serialPort.setParameters(
                    baud,
                    UsbSerialPort.DATABITS_8,
                    UsbSerialPort.STOPBITS_1,
                    UsbSerialPort.PARITY_NONE,
                )
                val probe = runCatching {
                    serialPort.write("ATI\r".toByteArray(StandardCharsets.US_ASCII), WRITE_TIMEOUT_MS)
                    val buf = ByteArray(128)
                    val read = serialPort.read(buf, PROBE_TIMEOUT_MS)
                    if (read > 0) String(buf, 0, read, StandardCharsets.US_ASCII) else ""
                }.getOrDefault("")
                if (probe.contains("ELM", ignoreCase = true) || probe.contains(">")) {
                    selectedBaud = baud
                    break
                }
            }
            serialPort.setParameters(
                selectedBaud,
                UsbSerialPort.DATABITS_8,
                UsbSerialPort.STOPBITS_1,
                UsbSerialPort.PARITY_NONE,
            )
            port = serialPort
            Unit
        }
    }

    override suspend fun sendCommand(command: String): Result<String> = commandMutex.withLock {
        withContext(Dispatchers.IO) {
            runCatching {
                val activePort = port ?: error("USB serial port not connected")
                val payload = "${command.trim()}\r".toByteArray(StandardCharsets.US_ASCII)
                activePort.write(payload, WRITE_TIMEOUT_MS)

                val sb = StringBuilder(64)
                val buf = ByteArray(256)
                val deadline = System.currentTimeMillis() + READ_TIMEOUT_MS
                while (System.currentTimeMillis() < deadline) {
                    val read = activePort.read(buf, 250)
                    if (read > 0) {
                        val chunk = String(buf, 0, read, StandardCharsets.US_ASCII)
                        sb.append(chunk)
                        if (chunk.contains('>')) break
                    }
                }
                sb.toString()
            }
        }
    }

    override suspend fun disconnect() = withContext(Dispatchers.IO) {
        runCatching { port?.close() }
        port = null
    }

    companion object {
        private val BAUD_RATES = listOf(38400, 115200, 9600)
        private const val WRITE_TIMEOUT_MS = 1000
        private const val PROBE_TIMEOUT_MS = 500
        private const val READ_TIMEOUT_MS = 3000L
    }
}
