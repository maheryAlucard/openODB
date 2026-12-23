package com.openobd.app.core.transport

/**
 * Bluetooth Low Energy (GATT serial) transport scaffold (Phase 4).
 */
class BleTransport(
    private val deviceAddress: String,
    override val name: String = "BLE ($deviceAddress)",
) : ObdTransport {
    override suspend fun connect(): Result<Unit> =
        Result.failure(NotImplementedError("Implement BLE GATT auto-detection in Phase 4"))

    override suspend fun sendCommand(command: String): Result<String> =
        Result.failure(NotImplementedError("Implement BLE GATT write/notify in Phase 4"))

    override suspend fun disconnect() = Unit
}
