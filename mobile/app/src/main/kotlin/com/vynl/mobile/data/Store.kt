package com.vynl.mobile.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import com.vynl.mobile.remote.DesktopPlaylist
import org.json.JSONArray
import java.io.File

private const val SCHEMA_VERSION = 7

class Store(context: Context) {
    private val files = File(context.filesDir, "music")

    fun coverFile(trackId: String, ext: String = "jpg"): File {
        val folder = File(files, "covers").apply { mkdirs() }
        return File(folder, "${safeName(trackId)}.${ext}")
    }

    fun audioDir(): File = File(files, "audio").apply { mkdirs() }

    fun audioName(trackId: String): String = safeName(trackId)

    fun audioFile(trackId: String, ext: String): File {
        val safeExt = ext.lowercase().ifBlank { "m4a" }.replace(Regex("[^a-z0-9]"), "")
        return File(audioDir(), "${audioName(trackId)}.$safeExt")
    }

    private fun resolveCoverPath(raw: String?): String? {
        val v = raw?.takeIf { it.isNotBlank() } ?: return null
        val f = File(v)
        return if (f.isAbsolute) v else File(File(files, "covers"), v).absolutePath
    }

    private fun resolveAudioPath(raw: String?): String? {
        val v = raw?.takeIf { it.isNotBlank() } ?: return null
        val f = File(v)
        return if (f.isAbsolute) v else File(File(files, "audio"), v).absolutePath
    }

    private fun safeName(value: String): String {
        val sanitized = value.replace(Regex("[^A-Za-z0-9_-]"), "_").take(48)
        if (sanitized == value) return sanitized
        val digest = java.security.MessageDigest.getInstance("SHA-256")
            .digest(value.toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }.take(16)
        return "${sanitized}_$hex".take(64)
    }

    private class Helper(context: Context) :
        SQLiteOpenHelper(context, "vynl.db", null, SCHEMA_VERSION) {
        override fun onCreate(db: SQLiteDatabase) {
            db.execSQL(
                """
                CREATE TABLE tracks (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    artist TEXT NOT NULL,
                    album TEXT,
                    duration REAL NOT NULL DEFAULT 0,
                    cover TEXT,
                    audio_path TEXT,
                    cover_path TEXT,
                    ext TEXT,
                    mtime INTEGER,
                    lyrics TEXT,
                    added_at INTEGER NOT NULL
                )
                """.trimIndent(),
            )
            db.execSQL(
                """
                CREATE TABLE playlists (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL DEFAULT 0,
                    cover TEXT
                )
                """.trimIndent(),
            )
            db.execSQL(
                """
                CREATE TABLE playlist_tracks (
                    playlist_id TEXT NOT NULL,
                    track_id TEXT NOT NULL,
                    position INTEGER NOT NULL,
                    PRIMARY KEY (playlist_id, track_id)
                )
                """.trimIndent(),
            )
            db.execSQL(
                """
                CREATE TABLE desktop_playlists (
                    playlist_id TEXT NOT NULL PRIMARY KEY
                )
                """.trimIndent(),
            )
            db.execSQL(
                """
                CREATE TABLE playlist_marks (
                    playlist_id TEXT NOT NULL,
                    track_id TEXT NOT NULL,
                    add_at INTEGER NOT NULL DEFAULT 0,
                    remove_at INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (playlist_id, track_id)
                )
                """.trimIndent(),
            )
            db.execSQL(
                "CREATE INDEX IF NOT EXISTS index_playlist_marks_track_id ON playlist_marks (track_id)",
            )
            db.execSQL(
                "CREATE INDEX IF NOT EXISTS index_playlist_tracks_track_id ON playlist_tracks (track_id)",
            )
        }

        override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
            if (oldVersion < 2) {
                db.execSQL("ALTER TABLE tracks ADD COLUMN ext TEXT")
                db.execSQL("ALTER TABLE tracks ADD COLUMN mtime INTEGER")
                db.execSQL("ALTER TABLE tracks ADD COLUMN lyrics TEXT")
            }
            if (oldVersion < 3) {
                db.execSQL("ALTER TABLE playlists ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0")
                db.execSQL("UPDATE playlists SET updated_at = created_at")
            }
            if (oldVersion < 4) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS desktop_playlists (
                        playlist_id TEXT NOT NULL PRIMARY KEY
                    )
                    """.trimIndent(),
                )
                db.execSQL(
                    "INSERT OR IGNORE INTO desktop_playlists (playlist_id) " +
                        "SELECT id FROM playlists WHERE id LIKE 'dt-%'",
                )
            }
            if (oldVersion < 5) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS playlist_marks (
                        playlist_id TEXT NOT NULL,
                        track_id TEXT NOT NULL,
                        add_at INTEGER NOT NULL DEFAULT 0,
                        remove_at INTEGER NOT NULL DEFAULT 0,
                        PRIMARY KEY (playlist_id, track_id)
                    )
                    """.trimIndent(),
                )
            }
            if (oldVersion < 6) {
                db.execSQL(
                    "CREATE INDEX IF NOT EXISTS index_playlist_tracks_track_id ON playlist_tracks (track_id)",
                )
                db.execSQL(
                    "CREATE INDEX IF NOT EXISTS index_playlist_marks_track_id ON playlist_marks (track_id)",
                )
            }
            if (oldVersion < 7) {
                db.execSQL("ALTER TABLE playlists ADD COLUMN cover TEXT")
            }
        }
    }

    private val dbMutex = Any()
    @Volatile private var helper = Helper(context)
    private val appContext = context.applicationContext

    private fun recreateCorruptedDb() {
        synchronized(dbMutex) {
            runCatching { helper.close() }
            for (suffix in listOf("", "-wal", "-shm", "-journal")) {
                runCatching { appContext.getDatabasePath("vynl.db$suffix")?.delete() }
            }
            helper = Helper(appContext)
        }
    }

    private fun writableDb(): SQLiteDatabase = synchronized(dbMutex) {
        try {
            helper.writableDatabase
        } catch (error: android.database.sqlite.SQLiteDatabaseCorruptException) {
            android.util.Log.e("Vynl", "database is corrupt; rebuilding", error)
            recreateCorruptedDb()
            helper.writableDatabase
        }
    }

    private fun readableDb(): SQLiteDatabase = synchronized(dbMutex) {
        try {
            helper.readableDatabase
        } catch (error: android.database.sqlite.SQLiteDatabaseCorruptException) {
            android.util.Log.e("Vynl", "database is corrupt; rebuilding", error)
            recreateCorruptedDb()
            helper.readableDatabase
        }
    }

    private fun <T> dbCall(call: () -> T): T = try {
        call()
    } catch (error: android.database.sqlite.SQLiteDatabaseLockedException) {
        android.util.Log.e("Vynl", "database is locked; retrying", error)
        Thread.sleep(120)
        call()
    } catch (error: android.database.sqlite.SQLiteDatabaseCorruptException) {
        android.util.Log.e("Vynl", "database is corrupt; rebuilding and retrying", error)
        recreateCorruptedDb()
        call()
    } catch (error: IllegalStateException) {
        android.util.Log.e("Vynl", "database connection was closed during the operation; reopening and retrying", error)
        call()
    }

    fun addTrack(
        track: CatalogueTrack,
        ext: String? = null,
        mtime: Long? = null,
        lyrics: String? = null,
    ) {
        dbCall {
        val db = writableDb()
        db.insertWithOnConflict(
            "tracks",
            null,
            ContentValues().apply {
                put("id", track.id)
                put("title", track.title)
                put("artist", track.artist)
                put("album", track.album)
                put("duration", track.duration)
                put("cover", track.cover)
                put("ext", ext)
                put("mtime", mtime)
                put("lyrics", lyrics)
                put("added_at", System.currentTimeMillis())
            },
            SQLiteDatabase.CONFLICT_IGNORE,
        )
        val values = ContentValues().apply {
            put("title", track.title)
            put("artist", track.artist)
            put("album", track.album)
            put("duration", track.duration)
            put("cover", track.cover)
            if (ext != null) put("ext", ext)
            if (mtime != null) put("mtime", mtime)
            if (lyrics != null) put("lyrics", lyrics)
        }
        db.update("tracks", values, "id = ?", arrayOf(track.id))
        }
    }

    fun setAudioPath(trackId: String, path: String, mtime: Long? = null) {
        dbCall {
        writableDb().update(
            "tracks",
            ContentValues().apply {
                put("audio_path", path)
                put("mtime", mtime ?: System.currentTimeMillis())
            },
            "id = ?",
            arrayOf(trackId),
        )
        }
    }

    fun clearAudio() {
        dbCall {
        writableDb().update(
            "tracks",
            ContentValues().apply { put("audio_path", "") },
            null,
            null,
        )
        }
    }

    fun clearCovers() {
        dbCall {
        writableDb().update(
            "tracks",
            ContentValues().apply { put("cover_path", "") },
            null,
            null,
        )
        }
    }

    fun localMtimes(): Map<String, Long> = dbCall {
        val result = mutableMapOf<String, Long>()
        readableDb().rawQuery(
            "SELECT id, mtime FROM tracks WHERE mtime IS NOT NULL",
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                result[cursor.getString(0)] = cursor.getLong(1)
            }
        }
        result
    }

    fun localAudioPaths(): Map<String, String> = dbCall {
        val result = mutableMapOf<String, String>()
        readableDb().rawQuery(
            "SELECT id, audio_path FROM tracks WHERE audio_path IS NOT NULL AND audio_path != ''",
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val path = resolveAudioPath(cursor.getString(1)) ?: continue
                result[cursor.getString(0)] = path
            }
        }
        result
    }

    fun setCoverPath(trackId: String, path: String) {
        dbCall {
        writableDb().update(
            "tracks",
            ContentValues().apply { put("cover_path", path) },
            "id = ?",
            arrayOf(trackId),
        )
        }
    }

    fun playlistCovers(limitPerPlaylist: Int = 4): Map<String, List<Pair<String?, String?>>> = dbCall { playlistCoversInternal(limitPerPlaylist) }

    private fun playlistCoversInternal(limitPerPlaylist: Int = 4): Map<String, List<Pair<String?, String?>>> {
        val result = mutableMapOf<String, MutableList<Pair<String?, String?>>>()
        readableDb().rawQuery(
            """
            SELECT pt.playlist_id, t.cover_path, t.cover
            FROM playlist_tracks pt
            JOIN tracks t ON t.id = pt.track_id
            WHERE (t.cover_path IS NOT NULL AND t.cover_path != '') OR (t.cover IS NOT NULL AND t.cover != '')
            ORDER BY pt.playlist_id ASC, pt.position ASC
            """.trimIndent(),
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                val id = cursor.getString(0)
                val list = result.getOrPut(id) { mutableListOf() }
                if (list.size >= limitPerPlaylist) continue
                val local = resolveCoverPath(cursor.getString(1))
                val remote = cursor.getString(2)?.takeIf { it.isNotBlank() }
                val pair = Pair(local, remote)
                if (list.lastOrNull() != pair) list += pair
            }
        }
        return result
    }

    fun tracks(): List<LocalTrack> = dbCall {
        val result = mutableListOf<LocalTrack>()
        readableDb().rawQuery(
            "SELECT id, title, artist, album, duration, cover, audio_path, cover_path, ext, mtime FROM tracks ORDER BY added_at DESC",
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                result += LocalTrack(
                    id = cursor.getString(0),
                    title = cursor.getString(1),
                    artist = cursor.getString(2),
                    album = cursor.getString(3),
                    duration = cursor.getDouble(4),
                    cover = cursor.getString(5),
                    audioPath = resolveAudioPath(cursor.getString(6)),
                    coverPath = resolveCoverPath(cursor.getString(7)),
                    ext = cursor.getString(8),
                    mtime = cursor.takeIf { !cursor.isNull(9) }?.let { cursor.getLong(9) },
                    lyrics = null,
                )
            }
        }
        result
    }

    fun playlists(): List<LocalPlaylist> = dbCall {
        val result = mutableListOf<LocalPlaylist>()
        readableDb().rawQuery(
            """
            SELECT p.id, p.name, p.created_at, p.updated_at, COUNT(t.track_id), p.cover
            FROM playlists p
            LEFT JOIN playlist_tracks t ON t.playlist_id = p.id
            GROUP BY p.id, p.name, p.created_at, p.updated_at, p.cover
            ORDER BY p.created_at ASC
            """.trimIndent(),
            null,
        ).use { cursor ->
            while (cursor.moveToNext()) {
                result += LocalPlaylist(
                    id = cursor.getString(0),
                    name = cursor.getString(1),
                    createdAt = cursor.getLong(2),
                    updatedAt = cursor.getLong(3),
                    trackCount = cursor.getInt(4),
                    cover = cursor.getString(5)?.takeIf { it.isNotBlank() },
                )
            }
        }
        val order = storedCustomOrder()
        if (order.isNullOrEmpty()) {
            result
        } else {
            val rank = order.withIndex().associate { it.value to it.index }
            result.sortedWith(
                compareBy<LocalPlaylist> {
                    rank[it.id] ?: Int.MAX_VALUE
                }.thenBy { it.createdAt },
            )
        }
    }

    @Volatile
    private var cachedOrder: Pair<Long, List<String>?>? = null

    private fun sanitizeOrderIds(ids: List<String>): List<String> {
        val pattern = Regex("[A-Za-z0-9_-]+")
        return ids.asSequence()
            .map { it.trim() }
            .filter { it.length in 1..256 && pattern.matches(it) }
            .distinct()
            .take(2_000)
            .toList()
    }

    fun storedCustomOrder(): List<String>? {
        val file = File(files, "library_order.json")
        if (!file.isFile) return null
        val mtime = file.lastModified()
        cachedOrder?.let { (cachedMtime, cachedIds) ->
            if (cachedMtime == mtime) return cachedIds
        }
        val ids = runCatching {
            val json = org.json.JSONObject(file.readText(Charsets.UTF_8))
            val array = json.optJSONArray("orderIds") ?: return@runCatching null
            (0 until array.length())
                .map { array.optString(it) }
                .filter { it.isNotBlank() }
                .takeIf { it.isNotEmpty() }
        }.getOrNull()?.let { sanitizeOrderIds(it) }
        cachedOrder = mtime to ids
        return ids
    }

    fun storedCustomOrderUpdatedAt(): Long {
        val file = File(files, "library_order.json")
        if (!file.isFile) return 0L
        return runCatching {
            org.json.JSONObject(file.readText(Charsets.UTF_8))
                .optLong("updatedAt", 0L)
        }.getOrDefault(0L)
    }

    fun setCustomOrder(ids: List<String>, updatedAt: Long = System.currentTimeMillis()) {
        files.mkdirs()
        val json = org.json.JSONObject().apply {
            put("orderIds", org.json.JSONArray(sanitizeOrderIds(ids)))
            put("updatedAt", updatedAt)
        }
        val file = File(files, "library_order.json")
        val tmp = File(files, "library_order.json.${System.currentTimeMillis()}.${(0..0xffff).random().toString(16)}.tmp")
        tmp.writeText(json.toString(), Charsets.UTF_8)
        if (!tmp.renameTo(file)) {
            file.writeBytes(tmp.readBytes())
            tmp.delete()
        }
        cachedOrder = null
    }

    fun playlist(id: String): LocalPlaylist? = dbCall {
        readableDb().rawQuery(
            """
            SELECT p.id, p.name, p.created_at, p.updated_at,
                   (SELECT COUNT(*) FROM playlist_tracks t WHERE t.playlist_id = p.id)
            FROM playlists p WHERE p.id = ?
            """.trimIndent(),
            arrayOf(id),
        ).use { cursor ->
            if (cursor.moveToNext()) {
                return@dbCall LocalPlaylist(
                    id = cursor.getString(0),
                    name = cursor.getString(1),
                    createdAt = cursor.getLong(2),
                    updatedAt = cursor.getLong(3),
                    trackCount = cursor.getInt(4),
                )
            }
        }
        null
    }

    @Synchronized
    fun createPlaylist(name: String): String = dbCall {
        val trimmed = name.trim().ifEmpty { "New playlist" }
        readableDb().rawQuery("SELECT 1 FROM playlists WHERE LOWER(TRIM(name)) = LOWER(?) LIMIT 1", arrayOf(trimmed)).use { c ->
            if (c.moveToFirst()) throw IllegalStateException("Playlist name already exists")
        }
        val id = "pl-${System.currentTimeMillis().toString(36)}-${(0..0xffff).random().toString(16).padStart(4, '0')}"
        val now = System.currentTimeMillis()
        writableDb().insert(
            "playlists",
            null,
            ContentValues().apply {
                put("id", id)
                put("name", trimmed)
                put("created_at", now)
                put("updated_at", now)
            },
        )
        id
    }

    fun renamePlaylist(id: String, name: String) {
        dbCall {
        writableDb().update(
            "playlists",
            ContentValues().apply {
                put("name", name.trim().ifEmpty { "New playlist" })
                put("updated_at", System.currentTimeMillis())
            },
            "id = ?",
            arrayOf(id),
        )
        }
    }

    fun setPlaylistCover(id: String, cover: String?) {
        dbCall {
            writableDb().update(
                "playlists",
                ContentValues().apply { put("cover", cover) },
                "id = ?",
                arrayOf(id),
            )
        }
    }

    private fun touchPlaylist(id: String) {
        writableDb().update(
            "playlists",
            ContentValues().apply { put("updated_at", System.currentTimeMillis()) },
            "id = ?",
            arrayOf(id),
        )
    }

    @Synchronized
    fun deletePlaylist(id: String) {
        dbCall {
        val db = writableDb()
        db.beginTransaction()
        try {
            db.delete("playlist_tracks", "playlist_id = ?", arrayOf(id))
            db.delete("playlists", "id = ?", arrayOf(id))
            db.delete("desktop_playlists", "playlist_id = ?", arrayOf(id))
            db.delete("playlist_marks", "playlist_id = ?", arrayOf(id))
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        }
    }


    private fun deletePlaylist(id: String, db: SQLiteDatabase) {
        db.delete("playlist_tracks", "playlist_id = ?", arrayOf(id))
        db.delete("playlists", "id = ?", arrayOf(id))
        db.delete("desktop_playlists", "playlist_id = ?", arrayOf(id))
        db.delete("playlist_marks", "playlist_id = ?", arrayOf(id))
    }

    private fun readMarks(
        db: SQLiteDatabase,
        playlistId: String,
    ): Map<String, Pair<Long, Long>> {
        val marks = mutableMapOf<String, Pair<Long, Long>>()
        db.rawQuery(
            "SELECT track_id, add_at, remove_at FROM playlist_marks WHERE playlist_id = ?",
            arrayOf(playlistId),
        ).use { cursor ->
            while (cursor.moveToNext()) {
                marks[cursor.getString(0)] = cursor.getLong(1) to cursor.getLong(2)
            }
        }
        return marks
    }

    private fun readTrackKeys(db: SQLiteDatabase, playlistId: String): List<String> {
        val ids = mutableListOf<String>()
        db.rawQuery(
            "SELECT track_id FROM playlist_tracks WHERE playlist_id = ? ORDER BY position ASC",
            arrayOf(playlistId),
        ).use { cursor ->
            while (cursor.moveToNext()) ids += cursor.getString(0)
        }
        return ids.map { "ytm:$it" }
    }

    private fun trackKey(track: CatalogueTrack): String = "ytm:${track.id.trim()}"

    private fun isDesktopPlaylist(id: String): Boolean {
        if (id.startsWith("dt-")) return true
        return writableDb().rawQuery(
            "SELECT 1 FROM desktop_playlists WHERE playlist_id = ?",
            arrayOf(id),
        ).use { cursor -> cursor.moveToFirst() }
    }

    @Synchronized
    fun replaceDesktopPlaylists(
        lists: List<DesktopPlaylist>,
        protect: Set<String> = emptySet(),
        removeMissing: Boolean = true,
    ) {
        dbCall {
        val db = writableDb()
        db.beginTransaction()
        try {
            val owned = mutableSetOf<String>()
            db.rawQuery("SELECT playlist_id FROM desktop_playlists", null).use { cursor ->
                while (cursor.moveToNext()) owned += cursor.getString(0)
            }
            db.rawQuery("SELECT id FROM playlists WHERE id LIKE 'dt-%'", null).use { cursor ->
                while (cursor.moveToNext()) owned += cursor.getString(0)
            }
            val incoming = lists.map { it.id }.toSet()
            if (removeMissing) {
                for (id in owned) {
                    if (id in incoming || id in protect) continue
                    deletePlaylist(id, db)
                }
                db.delete("desktop_playlists", null, null)
            }

            val now = System.currentTimeMillis()
            for (list in lists) {
                val id = list.id
                val existingMarks = readMarks(db, id)
                val localTrackIds = mutableListOf<String>()
                db.rawQuery(
                    "SELECT track_id FROM playlist_tracks WHERE playlist_id = ? ORDER BY position ASC",
                    arrayOf(id),
                ).use { cursor ->
                    while (cursor.moveToNext()) localTrackIds += cursor.getString(0)
                }
                val incomingKeys = (list.trackIds + list.streamed.map { it.id })
                    .distinct()
                    .map { "ytm:$it" }

                val visibleOrder = mutableListOf<String>()
                for (key in incomingKeys) {
                    val (add, remove) = existingMarks[key] ?: (0L to 0L)
                    if (add == 0L && remove == 0L) {
                        visibleOrder += key
                    } else if (add >= remove) {
                        visibleOrder += key
                    }
                }
                val incomingSet = incomingKeys.toHashSet()
                for (trackId in localTrackIds) {
                    val key = "ytm:$trackId"
                    if (key !in incomingSet) {
                        visibleOrder += key
                    }
                }

                val created = list.createdAt.takeIf { it > 0 } ?: now
                val updated = list.updatedAt.takeIf { it > 0 } ?: now
                val existingCover = db.rawQuery("SELECT cover FROM playlists WHERE id = ?", arrayOf(id)).use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                }
                db.insertWithOnConflict(
                    "playlists",
                    null,
                    ContentValues().apply {
                        put("id", id)
                        put("name", list.name)
                        put("created_at", created)
                        put("updated_at", updated)
                        put("cover", list.cover ?: existingCover)
                    },
                    SQLiteDatabase.CONFLICT_REPLACE,
                )
                db.insertWithOnConflict(
                    "desktop_playlists",
                    null,
                    ContentValues().apply { put("playlist_id", id) },
                    SQLiteDatabase.CONFLICT_REPLACE,
                )
                db.delete("playlist_tracks", "playlist_id = ?", arrayOf(id))
                var position = 0
                for (key in visibleOrder) {
                    db.insertWithOnConflict(
                        "playlist_tracks",
                        null,
                        ContentValues().apply {
                            put("playlist_id", id)
                            put("track_id", key.removePrefix("ytm:"))
                            put("position", position++)
                        },
                        SQLiteDatabase.CONFLICT_REPLACE,
                    )
                }
                for (key in incomingKeys) {
                    val existing = existingMarks[key]
                    val add = existing?.first ?: 0L
                    val remove = existing?.second ?: 0L
                    if (add == 0L && remove == 0L) {
                        upsertMark(db, id, key, add_at = now, remove_at = 0L)
                    }
                }
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        }
    }

    private fun capMarks(map: MutableMap<String, Long>) {
        val keep = map.entries
            .sortedWith(compareByDescending<Map.Entry<String, Long>> { it.value }.thenBy { it.key })
            .take(10_000)
            .map { it.key }
            .toSet()
        if (keep.size < map.size) {
            map.keys.retainAll(keep)
        }
    }

    private fun upsertMark(
        db: SQLiteDatabase,
        playlistId: String,
        trackKey: String,
        add_at: Long,
        remove_at: Long,
    ) {
        db.insertWithOnConflict(
            "playlist_marks",
            null,
            ContentValues().apply {
                put("playlist_id", playlistId)
                put("track_id", trackKey)
                put("add_at", add_at)
                put("remove_at", remove_at)
            },
            SQLiteDatabase.CONFLICT_REPLACE,
        )
    }

    @Synchronized
    fun addToPlaylist(playlistId: String, track: CatalogueTrack) {
        addTrack(track)
        dbCall {
        val db = writableDb()
        db.beginTransaction()
        try {
            val position = db.rawQuery(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?",
                arrayOf(playlistId),
            ).use { cursor ->
                if (cursor.moveToFirst()) cursor.getInt(0) else 0
            }
            db.insertWithOnConflict(
                "playlist_tracks",
                null,
                ContentValues().apply {
                    put("playlist_id", playlistId)
                    put("track_id", track.id)
                    put("position", position)
                },
                SQLiteDatabase.CONFLICT_REPLACE,
            )
            val now = System.currentTimeMillis()
            val existing = readMarks(db, playlistId)["ytm:${track.id}"]
            upsertMark(
                db,
                playlistId,
                "ytm:${track.id}",
                add_at = maxOf(now, existing?.first ?: 0L),
                remove_at = existing?.second ?: 0L,
            )
            touchPlaylist(playlistId)
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        }
    }

    @Synchronized
    fun removeFromPlaylist(playlistId: String, trackId: String) {
        dbCall {
        val db = writableDb()
        db.beginTransaction()
        try {
            db.delete(
                "playlist_tracks",
                "playlist_id = ? AND track_id = ?",
                arrayOf(playlistId, trackId),
            )
            val now = System.currentTimeMillis()
            val existing = readMarks(db, playlistId)["ytm:$trackId"]
            upsertMark(
                db,
                playlistId,
                "ytm:$trackId",
                add_at = existing?.first ?: 0L,
                remove_at = maxOf(now, existing?.second ?: 0L),
            )
            touchPlaylist(playlistId)
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        }
    }

    @Synchronized
    fun deleteTrack(trackId: String): List<String> = dbCall {
        val db = writableDb()
        val affected = mutableListOf<String>()
        db.beginTransaction()
        try {
            db.rawQuery(
                "SELECT DISTINCT playlist_id FROM playlist_tracks WHERE track_id = ?",
                arrayOf(trackId),
            ).use { cursor ->
                while (cursor.moveToNext()) {
                    affected += cursor.getString(0)
                }
            }
            val now = System.currentTimeMillis()
            for (id in affected) {
                val existing = readMarks(db, id)["ytm:$trackId"]
                upsertMark(
                    db,
                    id,
                    "ytm:$trackId",
                    add_at = existing?.first ?: 0L,
                    remove_at = maxOf(now, existing?.second ?: 0L),
                )
            }
            db.delete("playlist_tracks", "track_id = ?", arrayOf(trackId))
            db.delete("tracks", "id = ?", arrayOf(trackId))
            for (id in affected) {
                touchPlaylist(id)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        affected
    }

    fun playlistTracks(playlistId: String): List<LocalTrack> = dbCall {
        val result = mutableListOf<LocalTrack>()
        readableDb().rawQuery(
            """
            SELECT t.id, t.title, t.artist, t.album, t.duration, t.cover, t.audio_path, t.cover_path, t.ext, t.mtime
            FROM playlist_tracks p
            JOIN tracks t ON t.id = p.track_id
            WHERE p.playlist_id = ?
            ORDER BY p.position ASC
            """.trimIndent(),
            arrayOf(playlistId),
        ).use { cursor ->
            while (cursor.moveToNext()) {
                result += LocalTrack(
                    id = cursor.getString(0),
                    title = cursor.getString(1),
                    artist = cursor.getString(2),
                    album = cursor.getString(3),
                    duration = cursor.getDouble(4),
                    cover = cursor.getString(5),
                    audioPath = resolveAudioPath(cursor.getString(6)),
                    coverPath = resolveCoverPath(cursor.getString(7)),
                    ext = cursor.getString(8),
                    mtime = cursor.takeIf { !cursor.isNull(9) }?.let { cursor.getLong(9) },
                    lyrics = null,
                )
            }
        }
        result
    }

    fun findPrivateTrack(trackId: String): LocalTrack? = dbCall {
        readableDb().rawQuery(
            "SELECT id, title, artist, album, duration, cover, audio_path, cover_path, ext, mtime, lyrics FROM tracks WHERE id = ?",
            arrayOf(trackId),
        ).use { cursor ->
            if (cursor.moveToNext()) {
                return@dbCall LocalTrack(
                    id = cursor.getString(0),
                    title = cursor.getString(1),
                    artist = cursor.getString(2),
                    album = cursor.getString(3),
                    duration = cursor.getDouble(4),
                    cover = cursor.getString(5),
                    audioPath = resolveAudioPath(cursor.getString(6)),
                    coverPath = resolveCoverPath(cursor.getString(7)),
                    ext = cursor.getString(8),
                    mtime = cursor.takeIf { !cursor.isNull(9) }?.let { cursor.getLong(9) },
                    lyrics = cursor.getString(10),
                )
            }
        }
        null
    }

}
data class LocalTrack(
    val id: String,
    val title: String,
    val artist: String,
    val album: String?,
    val duration: Double,
    val cover: String?,
    val audioPath: String?,
    val coverPath: String?,
    val ext: String? = null,
    val mtime: Long? = null,
    val lyrics: String? = null,
) {
    val isDownloaded: Boolean
        get() = !audioPath.isNullOrEmpty()

    fun toCatalogue(): CatalogueTrack = CatalogueTrack(
        id = id,
        title = title,
        artist = artist,
        album = album,
        duration = duration,
        cover = coverPath ?: cover,
        explicit = false,
    )
}

data class LocalPlaylist(
    val id: String,
    val name: String,
    val createdAt: Long,
    val updatedAt: Long,
    val trackCount: Int,
    val cover: String? = null,
)

data class PlaylistSnapshot(
    val name: String,
    val createdAt: Long,
    val updatedAt: Long,
    val orderedTrackIds: List<String>,
    val marks: Map<String, Pair<Long, Long>>,
)
