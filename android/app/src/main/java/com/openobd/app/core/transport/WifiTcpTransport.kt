package com.openobd.app.core.transport

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.charset.StandardCharsets

/**
 * Low-latency Wi-Fi ELM327 TCP socket transport (typical default: 192.168.0.10:35000).
 */
class WifiTcpTransport(
    private val host: String = "192.168.0.10",
    private val port: Int = 35000,
    private val connectTimeoutMs: Int = 4000,
    private val readTimeoutMs: Int = 3000,
    override val name: String = "Wi-Fi ($host:$port)",
) : ObdTransport {
    private var socket: Socket? = null
    private var input: InputStream? = null
    private var output: OutputStream? = null
    private val commandMutex = Mutex()

    override suspend fun connect(): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            disconnect()
            val s = Socket().apply {
                tcpNoDelay = true
                soTimeout = readTimeoutMs
                connect(InetSocketAddress(host, port), connectTimeoutMs)
            }
            socket = s
            input = s.getInputStream()
            output = s.getOutputStream()
            Unit
        }
    }

    override suspend fun sendCommand(command: String): Result<String> = commandMutex.withLock {
        withContext(Dispatchers.IO) {
            runCatching {
                val out = output ?: error("Wi-Fi socket not connected")
                val inp = input ?: error("Wi-Fi socket not connected")

                val payload = "${command.trim()}\r".toByteArray(StandardCharsets.US_ASCII)
                out.write(payload)
                out.flush()

                val sb = StringBuilder(64)
                val buf = ByteArray(256)
                val deadline = System.currentTimeMillis() + readTimeoutMs
                while (System.currentTimeMillis() < deadline) {
                    val read = inp.read(buf)
                    if (read == -1) break
                    val chunk = String(buf, 0, read, StandardCharsets.US_ASCII)
                    sb.append(chunk)
                    if (chunk.contains('>')) break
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
}
