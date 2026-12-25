package com.openobd.app.core.transport

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.content.Context
import android.os.Build
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.nio.charset.StandardCharsets
import java.util.UUID

/**
 * Bluetooth Low Energy (GATT serial) transport with auto-detection for common ELM327 BLE profiles:
 * - `FFF0` (write `FFF2`, notify `FFF1`)
 * - `FFE0` (write/notify `FFE1`)
 * - Nordic UART (`6E400001-...`: write `6E400002-...`, notify `6E400003-...`)
 * - Generic fallback: first writable + notifiable characteristic pair in a non-standard service.
 */
class BleTransport(
    private val context: Context,
    private val deviceAddress: String,
    override val name: String = "BLE ($deviceAddress)",
) : ObdTransport {
    private var gatt: BluetoothGatt? = null
    private var writeChar: BluetoothGattCharacteristic? = null
    private var notifyChar: BluetoothGattCharacteristic? = null

    private val commandMutex = Mutex()
    private val responseBuffer = StringBuilder(128)
    @Volatile
    private var pendingResponse: CompletableDeferred<String>? = null
    @Volatile
    private var connectDeferred: CompletableDeferred<Unit>? = null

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
            val ready = CompletableDeferred<Unit>()
            connectDeferred = ready

            val callback = object : BluetoothGattCallback() {
                override fun onConnectionStateChange(
                    g: BluetoothGatt,
                    status: Int,
                    newState: Int,
                ) {
                    if (newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
                        if (!runCatching { g.requestMtu(185) }.getOrDefault(false)) {
                            g.discoverServices()
                        }
                    } else if (newState == BluetoothProfile.STATE_DISCONNECTED) {
                        ready.completeExceptionally(IllegalStateException("BLE disconnected (status=$status)"))
                        pendingResponse?.completeExceptionally(IllegalStateException("BLE disconnected"))
                    }
                }

                override fun onMtuChanged(g: BluetoothGatt, mtu: Int, status: Int) {
                    g.discoverServices()
                }

                override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
                    if (status != BluetoothGatt.GATT_SUCCESS) {
                        ready.completeExceptionally(IllegalStateException("GATT service discovery failed ($status)"))
                        return
                    }
                    val (w, n) = findSerialCharacteristics(g)
                    if (w == null || n == null) {
                        ready.completeExceptionally(
                            IllegalStateException("No supported ELM327 BLE serial service found"),
                        )
                        return
                    }
                    writeChar = w
                    notifyChar = n
                    if (!enableNotifications(g, n)) {
                        ready.complete(Unit)
                    }
                }

                override fun onDescriptorWrite(
                    g: BluetoothGatt,
                    descriptor: BluetoothGattDescriptor,
                    status: Int,
                ) {
                    ready.complete(Unit)
                }

                @Deprecated("Used on API < 33")
                override fun onCharacteristicChanged(
                    g: BluetoothGatt,
                    characteristic: BluetoothGattCharacteristic,
                ) {
                    @Suppress("DEPRECATION")
                    val bytes = characteristic.value ?: return
                    handleIncomingBytes(bytes)
                }

                override fun onCharacteristicChanged(
                    g: BluetoothGatt,
                    characteristic: BluetoothGattCharacteristic,
                    value: ByteArray,
                ) {
                    handleIncomingBytes(value)
                }
            }

            gatt = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                device.connectGatt(context, false, callback, android.bluetooth.BluetoothDevice.TRANSPORT_LE)
            } else {
                device.connectGatt(context, false, callback)
            }

            withTimeout(CONNECT_TIMEOUT_MS) {
                ready.await()
            }
            Unit
        }
    }

    @SuppressLint("MissingPermission")
    override suspend fun sendCommand(command: String): Result<String> = commandMutex.withLock {
        withContext(Dispatchers.IO) {
            runCatching {
                val activeGatt = gatt ?: error("BLE GATT not connected")
                val targetWrite = writeChar ?: error("BLE write characteristic missing")

                synchronized(responseBuffer) {
                    responseBuffer.setLength(0)
                }
                val deferred = CompletableDeferred<String>()
                pendingResponse = deferred

                val payload = "${command.trim()}\r".toByteArray(StandardCharsets.US_ASCII)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    val status = activeGatt.writeCharacteristic(
                        targetWrite,
                        payload,
                        BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT,
                    )
                    if (status != android.bluetooth.BluetoothStatusCodes.SUCCESS) {
                        error("BLE write failed (code=$status)")
                    }
                } else {
                    @Suppress("DEPRECATION")
                    targetWrite.value = payload
                    @Suppress("DEPRECATION")
                    if (!activeGatt.writeCharacteristic(targetWrite)) {
                        error("BLE write request rejected")
                    }
                }

                withTimeout(COMMAND_TIMEOUT_MS) {
                    deferred.await()
                }
            }.also {
                pendingResponse = null
            }
        }
    }

    @SuppressLint("MissingPermission")
    override suspend fun disconnect() = withContext(Dispatchers.IO) {
        runCatching { gatt?.disconnect() }
        runCatching { gatt?.close() }
        gatt = null
        writeChar = null
        notifyChar = null
        connectDeferred = null
        pendingResponse = null
    }

    private fun handleIncomingBytes(bytes: ByteArray) {
        val chunk = String(bytes, StandardCharsets.US_ASCII)
        var complete: String? = null
        synchronized(responseBuffer) {
            responseBuffer.append(chunk)
            if (chunk.contains('>')) {
                complete = responseBuffer.toString()
            }
        }
        if (complete != null) {
            pendingResponse?.complete(complete!!)
        }
    }

    @SuppressLint("MissingPermission")
    private fun enableNotifications(g: BluetoothGatt, characteristic: BluetoothGattCharacteristic): Boolean {
        g.setCharacteristicNotification(characteristic, true)
        val cccd = characteristic.getDescriptor(CCCD_UUID) ?: return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            g.writeDescriptor(cccd, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE) ==
                android.bluetooth.BluetoothStatusCodes.SUCCESS
        } else {
            @Suppress("DEPRECATION")
            cccd.value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            @Suppress("DEPRECATION")
            g.writeDescriptor(cccd)
        }
    }

    private fun findSerialCharacteristics(
        g: BluetoothGatt,
    ): Pair<BluetoothGattCharacteristic?, BluetoothGattCharacteristic?> {
        // 1. Known ELM327 BLE profiles
        for ((svcUuid, wUuid, nUuid) in KNOWN_PROFILES) {
            val svc = g.getService(svcUuid) ?: continue
            val w = svc.getCharacteristic(wUuid)
            val n = svc.getCharacteristic(nUuid)
            if (w != null && n != null) return w to n
        }
        // 2. Fallback: first writable + notifiable characteristic pair
        for (svc in g.services) {
            val w = svc.characteristics.firstOrNull {
                (it.properties and BluetoothGattCharacteristic.PROPERTY_WRITE) != 0 ||
                    (it.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE) != 0
            }
            val n = svc.characteristics.firstOrNull {
                (it.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY) != 0 ||
                    (it.properties and BluetoothGattCharacteristic.PROPERTY_INDICATE) != 0
            }
            if (w != null && n != null) return w to n
        }
        return null to null
    }

    companion object {
        private const val CONNECT_TIMEOUT_MS = 8000L
        private const val COMMAND_TIMEOUT_MS = 4000L
        private val CCCD_UUID: UUID = UUID.fromString("00002902-0000-1000-8000-00805F9B34FB")

        private val KNOWN_PROFILES = listOf(
            Triple(
                UUID.fromString("0000FFF0-0000-1000-8000-00805F9B34FB"),
                UUID.fromString("0000FFF2-0000-1000-8000-00805F9B34FB"),
                UUID.fromString("0000FFF1-0000-1000-8000-00805F9B34FB"),
            ),
            Triple(
                UUID.fromString("0000FFE0-0000-1000-8000-00805F9B34FB"),
                UUID.fromString("0000FFE1-0000-1000-8000-00805F9B34FB"),
                UUID.fromString("0000FFE1-0000-1000-8000-00805F9B34FB"),
            ),
            Triple(
                UUID.fromString("6E400001-B5A3-F393-E0A9-E50E24DCCA9E"),
                UUID.fromString("6E400002-B5A3-F393-E0A9-E50E24DCCA9E"),
                UUID.fromString("6E400003-B5A3-F393-E0A9-E50E24DCCA9E"),
            ),
        )
    }
}
