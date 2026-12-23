package com.openobd.app.core.transport

/**
 * Wi-Fi TCP socket transport scaffold (typical default: 192.168.0.10:35000) (Phase 4).
 */
class WifiTcpTransport(
    private val host: String = "192.168.0.10",
    private val port: Int = 35000,
    override val name: String = "Wi-Fi ($host:$port)",
) : ObdTransport {
    override suspend fun connect(): Result<Unit> =
        Result.failure(NotImplementedError("Implement TCP socket with TCP_NODELAY in Phase 4"))

    override suspend fun sendCommand(command: String): Result<String> =
        Result.failure(NotImplementedError("Implement TCP command I/O in Phase 4"))

    override suspend fun disconnect() = Unit
}
