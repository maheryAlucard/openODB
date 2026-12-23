package com.openobd.app.core.transport

/**
 * RFCOMM / SPP Bluetooth Classic transport scaffold (Phase 4).
 */
class BluetoothClassicTransport(
    private val deviceAddress: String,
    override val name: String = "Bluetooth Classic ($deviceAddress)",
) : ObdTransport {
    override suspend fun connect(): Result<Unit> =
        Result.failure(NotImplementedError("Implement RFCOMM/SPP socket in Phase 4"))

    override suspend fun sendCommand(command: String): Result<String> =
        Result.failure(NotImplementedError("Implement RFCOMM command I/O in Phase 4"))

    override suspend fun disconnect() = Unit
}
