package com.openobd.app.core.transport

/**
 * USB OTG Serial transport scaffold for FTDI/CH340/CP210x ELM327 cables (Phase 4).
 */
class UsbSerialTransport(
    override val name: String = "USB Serial Adapter",
) : ObdTransport {
    override suspend fun connect(): Result<Unit> =
        Result.failure(NotImplementedError("Implement USB serial host driver in Phase 4"))

    override suspend fun sendCommand(command: String): Result<String> =
        Result.failure(NotImplementedError("Implement USB serial command I/O in Phase 4"))

    override suspend fun disconnect() = Unit
}
