package com.openobd.app.core

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import com.openobd.app.model.DtcHistoryItemUi
import com.openobd.app.model.DtcUi
import com.openobd.app.model.RecordedRow
import com.openobd.app.model.SavedSessionUi
import org.json.JSONObject

/**
 * Zero-dependency local SQLite persistence for recorded telemetry sessions, samples, and DTC scan history.
 */
class SessionDatabase(context: Context) :
    SQLiteOpenHelper(context.applicationContext, DB_NAME, null, DB_VERSION) {

    override fun onConfigure(db: SQLiteDatabase) {
        super.onConfigure(db)
        db.setForeignKeyConstraintsEnabled(true)
    }

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                vin TEXT NOT NULL,
                adapter_name TEXT NOT NULL,
                started_at_ms INTEGER NOT NULL,
                ended_at_ms INTEGER,
                sample_count INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent(),
        )
        db.execSQL(
            """
            CREATE TABLE telemetry_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id INTEGER NOT NULL,
                timestamp_ms INTEGER NOT NULL,
                values_json TEXT NOT NULL,
                FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX idx_samples_session ON telemetry_samples(session_id)")
        db.execSQL(
            """
            CREATE TABLE dtc_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                vin TEXT NOT NULL,
                code TEXT NOT NULL,
                status TEXT NOT NULL,
                title TEXT NOT NULL,
                seen_at_ms INTEGER NOT NULL
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX idx_dtc_history_seen ON dtc_history(seen_at_ms DESC)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Schema v1; future migrations will alter tables incrementally.
    }

    fun startSession(vin: String, adapterName: String, startedAtMs: Long): Long {
        val values = ContentValues().apply {
            put("vin", vin)
            put("adapter_name", adapterName)
            put("started_at_ms", startedAtMs)
            put("sample_count", 0)
        }
        return writableDatabase.insert("sessions", null, values)
    }

    fun appendSample(sessionId: Long, timestampMs: Long, values: Map<String, Double>) {
        if (sessionId <= 0L) return
        val json = JSONObject()
        values.forEach { (k, v) -> json.put(k, v) }
        val row = ContentValues().apply {
            put("session_id", sessionId)
            put("timestamp_ms", timestampMs)
            put("values_json", json.toString())
        }
        val db = writableDatabase
        db.beginTransaction()
        try {
            db.insert("telemetry_samples", null, row)
            db.execSQL(
                "UPDATE sessions SET sample_count = sample_count + 1 WHERE id = ?",
                arrayOf(sessionId),
            )
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun finishSession(sessionId: Long, endedAtMs: Long, sampleCount: Int) {
        if (sessionId <= 0L) return
        val values = ContentValues().apply {
            put("ended_at_ms", endedAtMs)
            put("sample_count", sampleCount)
        }
        writableDatabase.update("sessions", values, "id = ?", arrayOf(sessionId.toString()))
    }

    fun listRecentSessions(limit: Int = 20): List<SavedSessionUi> {
        val out = mutableListOf<SavedSessionUi>()
        readableDatabase.rawQuery(
            """
            SELECT id, vin, adapter_name, started_at_ms, ended_at_ms, sample_count
            FROM sessions
            ORDER BY started_at_ms DESC
            LIMIT ?
            """.trimIndent(),
            arrayOf(limit.toString()),
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val endedIdx = cursor.getColumnIndexOrThrow("ended_at_ms")
                out += SavedSessionUi(
                    id = cursor.getLong(cursor.getColumnIndexOrThrow("id")),
                    vin = cursor.getString(cursor.getColumnIndexOrThrow("vin")),
                    adapterName = cursor.getString(cursor.getColumnIndexOrThrow("adapter_name")),
                    startedAtMs = cursor.getLong(cursor.getColumnIndexOrThrow("started_at_ms")),
                    endedAtMs = if (cursor.isNull(endedIdx)) null else cursor.getLong(endedIdx),
                    sampleCount = cursor.getInt(cursor.getColumnIndexOrThrow("sample_count")),
                )
            }
        }
        return out
    }

    fun loadSessionRows(sessionId: Long): List<RecordedRow> {
        val out = mutableListOf<RecordedRow>()
        readableDatabase.rawQuery(
            """
            SELECT timestamp_ms, values_json
            FROM telemetry_samples
            WHERE session_id = ?
            ORDER BY timestamp_ms ASC, id ASC
            """.trimIndent(),
            arrayOf(sessionId.toString()),
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val ts = cursor.getLong(cursor.getColumnIndexOrThrow("timestamp_ms"))
                val jsonText = cursor.getString(cursor.getColumnIndexOrThrow("values_json"))
                val obj = runCatching { JSONObject(jsonText) }.getOrNull() ?: continue
                val map = linkedMapOf<String, Double>()
                val keys = obj.keys()
                while (keys.hasNext()) {
                    val key = keys.next()
                    map[key] = obj.optDouble(key, 0.0)
                }
                out += RecordedRow(timestampMs = ts, values = map)
            }
        }
        return out
    }

    fun deleteSession(sessionId: Long) {
        writableDatabase.delete("sessions", "id = ?", arrayOf(sessionId.toString()))
    }

    fun recordDtcScan(vin: String, dtcs: List<DtcUi>, seenAtMs: Long) {
        if (dtcs.isEmpty()) return
        val db = writableDatabase
        db.beginTransaction()
        try {
            for (dtc in dtcs) {
                val values = ContentValues().apply {
                    put("vin", vin)
                    put("code", dtc.code)
                    put("status", dtc.group.label)
                    put("title", dtc.title)
                    put("seen_at_ms", seenAtMs)
                }
                db.insert("dtc_history", null, values)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun listDtcHistory(limit: Int = 30): List<DtcHistoryItemUi> {
        val out = mutableListOf<DtcHistoryItemUi>()
        readableDatabase.rawQuery(
            """
            SELECT id, vin, code, status, title, seen_at_ms
            FROM dtc_history
            ORDER BY seen_at_ms DESC, id DESC
            LIMIT ?
            """.trimIndent(),
            arrayOf(limit.toString()),
        ).use { cursor ->
            while (cursor.moveToNext()) {
                out += DtcHistoryItemUi(
                    id = cursor.getLong(cursor.getColumnIndexOrThrow("id")),
                    vin = cursor.getString(cursor.getColumnIndexOrThrow("vin")),
                    code = cursor.getString(cursor.getColumnIndexOrThrow("code")),
                    status = cursor.getString(cursor.getColumnIndexOrThrow("status")),
                    title = cursor.getString(cursor.getColumnIndexOrThrow("title")),
                    seenAtMs = cursor.getLong(cursor.getColumnIndexOrThrow("seen_at_ms")),
                )
            }
        }
        return out
    }

    companion object {
        private const val DB_NAME = "openobd.db"
        private const val DB_VERSION = 1
    }
}
