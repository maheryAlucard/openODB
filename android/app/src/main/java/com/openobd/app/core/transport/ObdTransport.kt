package com.openobd.app.core.transport

/**
 * Platform I/O contract implemented by Bluetooth Classic, BLE, USB Serial, and Wi-Fi TCP.
 */
interface ObdTransport {
    val name: String
    suspend fun connect(): Result<Unit>
    suspend fun sendCommand(command: String): Result<String>
    suspend fun disconnect()
}
