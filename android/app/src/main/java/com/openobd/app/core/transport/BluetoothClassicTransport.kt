package com.openobd.app.core.transport

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.InputStream
import java.io.OutputStream
import java.nio.charset.StandardCharsets
import java.util.UUID

/**
 * RFCOMM / SPP Bluetooth Classic transport for ELM327 v1.5/v2.1 dongles.
 *
 * Attempts a standard secure SPP socket first, then falls back to an insecure RFCOMM socket
 * to accommodate clone ELM327 adapters.
 */
class BluetoothClassicTransport(
    private val context: Context,
    private val deviceAddress: String,
    override val name: String = "Bluetooth Classic ($deviceAddress)",
) : ObdTransport {
    private var socket: BluetoothSocket? = null
    private var input: InputStream? = null
    private var output: OutputStream? = null
    private val commandMutex = Mutex()

    @SuppressLint("MissingPermission")
    override suspend fun connect(): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            disconnect()
            val manager = context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
            val adapter: BluetoothAdapter = manager?.adapter
                ?: error("Bluetooth adapter unavailable")
            if (!adapter.isEnabled) {
                error("Bluetooth is disabled")
            }

            val device = adapter.getRemoteDevice(deviceAddress.trim().uppercase())
            runCatching { adapter.cancelDiscovery() }

            val connectedSocket = runCatching {
                device.createRfcommSocketToServiceRecord(SPP_UUID).also { it.connect() }
            }.getOrElse {
                device.createInsecureRfcommSocketToServiceRecord(SPP_UUID).also { it.connect() }
            }

            socket = connectedSocket
            input = connectedSocket.inputStream
            output = connectedSocket.outputStream
            Unit
        }
    }

    override suspend fun sendCommand(command: String): Result<String> = commandMutex.withLock {
        withContext(Dispatchers.IO) {
            runCatching {
                val out = output ?: error("Bluetooth socket not connected")
                val inp = input ?: error("Bluetooth socket not connected")

                val payload = "${command.trim()}\r".toByteArray(StandardCharsets.US_ASCII)
                out.write(payload)
                out.flush()

                val sb = StringBuilder(64)
                val buf = ByteArray(256)
                val deadline = System.currentTimeMillis() + COMMAND_TIMEOUT_MS
                var promptReceived = false
                while (System.currentTimeMillis() < deadline) {
                    val avail = inp.available()
                    if (avail > 0) {
                        val read = inp.read(buf, 0, minOf(buf.size, avail))
                        if (read == -1) break
                        val chunk = String(buf, 0, read, StandardCharsets.US_ASCII)
                        sb.append(chunk)
                        if (chunk.contains('>')) {
                            promptReceived = true
                            break
                        }
                    } else {
                        delay(10L)
                    }
                }
                if (!promptReceived) {
                    throw IllegalStateException("Bluetooth command timed out after ${COMMAND_TIMEOUT_MS}ms")
                }
                sb.toString()
            }
        }
    }

    override suspend fun disconnect() = withContext(Dispatchers.IO) {
        runCatching { input?.close() }
        runCatching { output?.close() }
        runCatching { socket?.close() }
        input = null
        output = null
        socket = null
    }

    companion object {
        private const val COMMAND_TIMEOUT_MS = 4000L
        private val SPP_UUID: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
    }
}
