package com.vynl.mobile.ui

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.compose.ui.graphics.toArgb
import com.vynl.mobile.data.SettingsStore
import com.vynl.mobile.data.CatalogueAlbumDetail
import com.vynl.mobile.data.CatalogueArtistDetail
import com.vynl.mobile.data.CataloguePlaylistDetail
import com.vynl.mobile.data.CatalogueRepository
import com.vynl.mobile.data.CatalogueResults
import com.vynl.mobile.data.CatalogueTrack
import com.vynl.mobile.data.Downloader
import com.vynl.mobile.data.mixFromJson
import com.vynl.mobile.data.mixToJson
import com.vynl.mobile.data.LocalPlaylist
import com.vynl.mobile.data.Lyrics
import com.vynl.mobile.data.LyricsStatus
import com.vynl.mobile.data.LocalTrack
import com.vynl.mobile.data.Store
import com.vynl.mobile.data.randomNickname
import com.vynl.mobile.data.resolveDisplayName
import com.vynl.mobile.playback.PlayerController
import com.vynl.mobile.remote.Desktop
import com.vynl.mobile.remote.DesktopHttpException
import com.vynl.mobile.remote.DesktopPlaylist
import com.vynl.mobile.remote.DesktopStreamed
import com.vynl.mobile.ui.theme.Accent
import com.vynl.mobile.update.AppUpdate
import com.vynl.mobile.update.Update
import android.util.Log
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

class AppViewModel(application: Application) : AndroidViewModel(application) {
    private val app: Application = application
    private val failureHandler = CoroutineExceptionHandler { _, error ->
        Log.e("Vynl", "background task failed", error)
        notice = "Something went wrong — try again"
    }
    private fun safeLaunch(block: suspend kotlinx.coroutines.CoroutineScope.() -> Unit) {
        viewModelScope.launch(failureHandler) { block() }
    }

    private val repository = CatalogueRepository()
    private val store = Store(application)
    private val downloader = Downloader(application, repository)
    val player = PlayerController(application, repository)

    var tab by mutableStateOf(0)
        private set

    private val _mix = MutableStateFlow<List<CatalogueTrack>>(emptyList())
    val mix: StateFlow<List<CatalogueTrack>> = _mix.asStateFlow()

    var mixLoading by mutableStateOf(false)
        private set

    var mixError by mutableStateOf<String?>(null)
        private set

    var mixLoadedAt = 0L
        private set

    private val _results = MutableStateFlow<CatalogueResults?>(null)
    val results: StateFlow<CatalogueResults?> = _results.asStateFlow()

    var browseQuery by mutableStateOf("")

    var browseSearching by mutableStateOf(false)
        private set

    var browseError by mutableStateOf<String?>(null)
        private set

    var detailTitle by mutableStateOf<String?>(null)
        private set

    var detailSubtitle by mutableStateOf<String?>(null)
        private set

    var detailCover by mutableStateOf<String?>(null)
        private set

    var detailTracks by mutableStateOf<List<CatalogueTrack>>(emptyList())
        private set

    var detailLoading by mutableStateOf(false)
        private set

    var detailError by mutableStateOf<String?>(null)
        private set

    var detailContinuation by mutableStateOf<String?>(null)
        private set

    private var detailGeneration = 0
    private var detailKind: String? = null
    private var detailId: String? = null

    private val _library = MutableStateFlow<List<LocalTrack>>(emptyList())
    val library: StateFlow<List<LocalTrack>> = _library.asStateFlow()

    private val _playlists = MutableStateFlow<List<LocalPlaylist>>(emptyList())
    val playlists: StateFlow<List<LocalPlaylist>> = _playlists.asStateFlow()

    val playlistCovers: MutableStateFlow<Map<String, List<Pair<String?, String?>>>> =
        MutableStateFlow(emptyMap())

    private val _playlistTracks = MutableStateFlow<List<LocalTrack>>(emptyList())
    val playlistTracks: StateFlow<List<LocalTrack>> = _playlistTracks.asStateFlow()

    var actionsTrack by mutableStateOf<CatalogueTrack?>(null)
        private set

    var playlistPickerFor by mutableStateOf<CatalogueTrack?>(null)
        private set

    var notice by mutableStateOf<String?>(null)
        private set

    var openPlaylistId by mutableStateOf<String?>(null)
        private set

    var lyricsOpen by mutableStateOf(false)
        private set

    private val _lyrics = MutableStateFlow<Lyrics?>(null)
    val lyrics: StateFlow<Lyrics?> = _lyrics.asStateFlow()

    var lyricsStatus by mutableStateOf(LyricsStatus.Loading)
        private set

    var lyricsAvailable by mutableStateOf(false)
        private set

    private var lyricsTrackId: String? = null
    private var lyricsGeneration = 0

    private val settings = SettingsStore(application)
    private val updater = AppUpdate(application)
    val desktop = Desktop(application)

    var displayName by mutableStateOf(settings.displayName)
        private set

    var nickname by mutableStateOf(settings.nickname.ifEmpty { randomNickname() })
        private set

    val greetingName: String
        get() = resolveDisplayName(displayName, nickname)

    var onboarded by mutableStateOf(settings.onboarded)
        private set

    var pairing by mutableStateOf(false)
        private set

    var syncing by mutableStateOf(false)
        private set

    var desktopOnline by mutableStateOf<Boolean?>(null)
        private set

    var syncStage by mutableStateOf("Syncing library")
        private set

    private val _syncProgress = MutableStateFlow(0f)
    val syncProgress: StateFlow<Float> = _syncProgress.asStateFlow()
    private val lyricMiss = mutableSetOf<String>()

    private val _update = MutableStateFlow<Update?>(null)
    val update: StateFlow<Update?> = _update.asStateFlow()

    var updateBusy by mutableStateOf(false)
        private set

    var updateProgress by mutableStateOf(0f)
        private set

    var updateDownloaded by mutableStateOf(false)
        private set

    private var updateFile: java.io.File? = null
    private var stagedBuild: Int? = null

    private val _installedVersion = MutableStateFlow("")
    val installedVersion: StateFlow<String> = _installedVersion.asStateFlow()

    private val _downloadedSize = MutableStateFlow("0 MB")
    val downloadedSize: StateFlow<String> = _downloadedSize.asStateFlow()

    private val cachingTracks = java.util.Collections.synchronizedSet(mutableSetOf<String>())
    private val offlineDownloadsMutex = Mutex()
    @Volatile private var clearingDownloads = false
    @Volatile private var offlineDownloadGeneration = 0

    init {
        if (settings.accentSet) {
            Accent.set(androidx.compose.ui.graphics.Color(settings.accent))
        }
        if (settings.nickname.isEmpty()) {
            settings.nickname = nickname
        }
        val (name, build) = updater.installedVersion()
        _installedVersion.value = name.ifEmpty { "$build" }
        measureDownloads()
        safeLaunch {
            val cached = withContext(Dispatchers.IO) {
                val file = java.io.File(getApplication<Application>().filesDir, "mix.json")
                runCatching { mixFromJson(file.readText()) }.getOrDefault(emptyList())
            }
            if (cached.isNotEmpty() && _mix.value.isEmpty()) {
                _mix.value = cached
            }
        }
        safeLaunch {
            runCatching { refreshStore() }
        }
    }

    fun completeOnboarding(name: String) {
        val trimmed = name.trim().take(32)
        settings.displayName = trimmed
        settings.onboarded = true
        displayName = trimmed
        onboarded = true
    }

    private fun isImageFile(file: java.io.File): Boolean {
        if (file.length() < 4L) return false
        val head = ByteArray(16)
        val read = runCatching { file.inputStream().use { it.read(head) } }.getOrDefault(-1)
        if (read < 4) return false
        val jpeg = head[0] == 0xFF.toByte() && head[1] == 0xD8.toByte()
        val png = head[0] == 0x89.toByte() && head[1] == 0x50.toByte()
            && head[2] == 0x4E.toByte() && head[3] == 0x47.toByte()
        val gif = head[0] == 0x47.toByte() && head[1] == 0x49.toByte() && head[2] == 0x46.toByte()
        val webp = head[0] == 0x52.toByte() && head[1] == 0x49.toByte()
            && head[2] == 0x46.toByte() && head[3] == 0x46.toByte()
        return jpeg || png || gif || webp
    }

    suspend fun pairDesktop(
        address: String,
        pin: String,
        alts: List<String> = emptyList(),
        fingerprint: String = "",
        autoSync: Boolean = true,
    ): String? {
        if (pairing) return "Already pairing"
        pairing = true
        val previousAddress = desktop.address
        val previousToken = desktop.token
        val previousFingerprint = desktop.fingerprint
        return try {
            val candidates = (listOf(address) + alts)
                .map { it.trim().removePrefix("http://").removePrefix("https://").removeSuffix("/") }
                .filter { it.isNotEmpty() }
                .distinct()
            var failure: String? = null
            for (candidate in candidates) {
                desktop.address = candidate
                desktop.token = ""
                desktop.fingerprint = fingerprint
                val pairError = desktop.pair(pin)
                if (pairError == null) {
                    desktopOnline = true
                    notice = "Paired with the desktop"
                    if (autoSync) syncLibrary()
                    return null
                }
                failure = pairError
            }
            desktop.address = previousAddress
            desktop.token = previousToken
            desktop.fingerprint = previousFingerprint
            failure ?: "No desktop address to try"
        } catch (error: Exception) {
            desktop.address = previousAddress
            desktop.token = previousToken
            desktop.fingerprint = previousFingerprint
            friendly(error)
        } finally {
            pairing = false
        }
    }

    fun pairDesktop(address: String, pin: String) {
        safeLaunch {
            pairDesktop(address, pin, autoSync = true)?.let { notice = it }
        }
    }

    fun handlePairLink(raw: String): Boolean {
        val payload = com.vynl.mobile.ui.screens.parsePairingPayload(raw) ?: return false
        safeLaunch {
            pairDesktop(
                address = payload.host,
                pin = payload.pin,
                alts = payload.alts,
                fingerprint = payload.fp,
                autoSync = true,
            )?.let { notice = it }
        }
        return true
    }

    fun unpairDesktop() {
        runCatching {
            desktop.address = ""
            desktop.token = ""
            desktop.fingerprint = ""
        }.onSuccess {
            desktopOnline = null
            notice = "The desktop is forgotten"
        }.onFailure { error ->
            Log.e("Vynl", "unpair failed", error)
            notice = "The desktop could not be forgotten"
        }
    }

    fun checkDesktop() {
        if (!desktop.paired) {
            desktopOnline = null
            return
        }
        safeLaunch {
            desktopOnline = null
            desktopOnline = desktop.health()
        }
    }

    fun syncLibrary() {
        if (!desktop.paired) {
            notice = "Pair with the desktop first"
            return
        }
        if (syncing) return
        safeLaunch {
            syncing = true
            notice = null
            syncStage = "Fetching catalog"
            _syncProgress.value = 0f
            try {
                val catalog = desktop.catalog()
                desktopOnline = true
                val manifest = desktop.syncManifest().associateBy { it.id }
                val playlistsResult = runCatching { desktop.playlists() }
                val playlists = playlistsResult.getOrDefault(emptyList())
                val existing = withContext(Dispatchers.IO) {
                    store.tracks().associateBy { it.id }
                }
                val localAudioPaths = withContext(Dispatchers.IO) {
                    store.localAudioPaths().filterValues { path -> java.io.File(path).exists() }
                }

                val toFetch = catalog.filter { track ->
                    val localMtime = existing[track.id]?.mtime
                    val missing = !localAudioPaths.containsKey(track.id)
                    val localHasMtime = localMtime != null && localMtime > 0
                    val trackMtime = track.mtime
                    val trackKnown = trackMtime != null && trackMtime > 0
                    val changed = trackKnown && (!localHasMtime || trackMtime != localMtime)
                    missing || changed
                }
                val fetchIds = toFetch.map { it.id }.toSet()

                syncStage = "Updating tracks"
                var updated = 0
                for (track in catalog) {
                    val previous = existing[track.id]
                    val lyrics = if (previous != null && previous.mtime == track.mtime && !previous.lyrics.isNullOrBlank()) {
                        previous.lyrics
                    } else if (lyricMiss.contains(track.id)) {
                        null
                    } else {
                        desktop.syncedLyrics(track.id)?.text ?: run {
                            lyricMiss += track.id
                            null
                        }
                    }
                    val ext = track.ext.ifBlank { manifest[track.id]?.ext ?: "m4a" }
                    val coverValue = track.cover
                    val unchanged = previous != null &&
                        previous.title == track.title &&
                        previous.artist == track.artist &&
                        previous.album == track.album &&
                        previous.duration == track.duration &&
                        previous.cover == coverValue &&
                        previous.ext.equals(ext, ignoreCase = true) &&
                        previous.mtime == track.mtime &&
                        previous.lyrics == lyrics
                    if (!unchanged) {
                        withContext(Dispatchers.IO) {
                            store.addTrack(
                                CatalogueTrack(
                                    id = track.id,
                                    title = track.title,
                                    artist = track.artist,
                                    album = track.album,
                                    duration = track.duration,
                                    cover = coverValue,
                                    explicit = false,
                                ),
                                ext = ext,
                                mtime = if (track.id in fetchIds) null else track.mtime,
                                lyrics = lyrics,
                            )
                        }
                    }
                    updated += 1
                    _syncProgress.value = if (catalog.isNotEmpty()) {
                        0.1f * updated / catalog.size.toFloat()
                    } else {
                        0f
                    }
                }

                syncStage = if (toFetch.isEmpty()) "Finishing up" else "Downloading 0 of ${toFetch.size}"
                _syncProgress.value = 0.1f
                var done = 0
                var failed = 0
                toFetch.forEach { track ->
                    try {
                        val m = manifest[track.id]
                        if (m == null) {
                            failed += 1
                            return@forEach
                        }
                        val ext = m.ext.ifBlank { track.ext.ifBlank { "m4a" } }
                        val audioDest = store.audioFile(track.id, ext)
                        val audio = desktop.downloadAudio(track.id, audioDest, onProgress = { progress ->
                            val ratio = if (toFetch.isNotEmpty()) {
                                (done + progress) / toFetch.size.toFloat()
                            } else 0f
                            _syncProgress.value = 0.1f + 0.8f * ratio
                        })
                        if (audio != null && audio > 0L) {
                            withContext(Dispatchers.IO) {
                                existing[track.id]?.audioPath
                                    ?.takeIf { it.isNotEmpty() && it != audioDest.absolutePath }
                                    ?.let { java.io.File(it).delete() }
                                store.setAudioPath(track.id, audioDest.absolutePath, track.mtime)
                            }
                            done += 1
                        } else {
                            failed += 1
                        }
                        val ratio = done / toFetch.size.toFloat().coerceAtLeast(1f)
                        _syncProgress.value = 0.1f + 0.8f * ratio
                        syncStage = "Downloading $done of ${toFetch.size}"
                        val coverDest = store.coverFile(track.id, "jpg")
                        if (coverDest.exists() && !isImageFile(coverDest)) {
                            coverDest.delete()
                        }
                        if (m.hasCover && !coverDest.exists()) {
                            val downloaded = desktop.downloadCover(track.id, coverDest)
                            if (downloaded == true && coverDest.exists() && isImageFile(coverDest)) {
                                withContext(Dispatchers.IO) {
                                    store.setCoverPath(track.id, coverDest.absolutePath)
                                }
                            } else {
                                coverDest.delete()
                            }
                        }
                    } catch (error: Exception) {
                        failed += 1
                    }
                }

                syncStage = "Updating playlists"
                _syncProgress.value = 0.92f
                for (playlist in playlists) {
                    for (streamed in playlist.streamed) {
                        withContext(Dispatchers.IO) {
                            store.addTrack(
                                CatalogueTrack(
                                    id = streamed.id,
                                    title = streamed.title,
                                    artist = streamed.artist,
                                    album = streamed.album,
                                    duration = streamed.duration ?: 0.0,
                                    cover = streamed.cover,
                                    explicit = false,
                                ),
                            )
                        }
                    }
                }

                syncStage = "Updating liked songs"
                _syncProgress.value = 0.94f
                val tasteResult = runCatching { desktop.taste() }
                var likedFailed = tasteResult.isFailure
                val liked = tasteResult.getOrNull().orEmpty()
                for (track in liked) {
                    withContext(Dispatchers.IO) {
                        store.addTrack(
                            CatalogueTrack(
                                id = track.id,
                                title = track.title,
                                artist = track.artist,
                                album = track.album,
                                duration = track.duration,
                                cover = track.cover,
                                explicit = false,
                            ),
                        )
                    }
                }

                val streamedIds = linkedSetOf<String>()
                for (playlist in playlists) for (s in playlist.streamed) if (s.id.isNotBlank()) streamedIds += s.id
                for (track in liked) if (track.id.isNotBlank()) streamedIds += track.id
                val localAfter = withContext(Dispatchers.IO) { store.localAudioPaths().filterValues { p -> java.io.File(p).exists() } }
                val missingStreamed = streamedIds.filter { it !in localAfter }
                var streamedDone = 0
                var streamedFailed = 0
                for ((index, id) in missingStreamed.withIndex()) {
                    syncStage = "Downloading streamed ${index + 1} of ${missingStreamed.size}"
                    _syncProgress.value = 0.94f + 0.04f * (index / missingStreamed.size.coerceAtLeast(1).toFloat())
                    try {
                        val dest = store.audioFile(id, "m4a")
                        val written = desktop.downloadStreamAudio(id, dest) { }
                        if (written != null && written > 0L) {
                            withContext(Dispatchers.IO) { store.setAudioPath(id, dest.absolutePath, null) }
                            streamedDone++
                        } else {
                            streamedFailed++
                        }
                    } catch (_: Exception) {
                        streamedFailed++
                    }
                }

                val syncLists = if (liked.isNotEmpty()) {
                    val likedKeys = liked.map { "ytm:${it.id}" }
                    val existingLiked = withContext(Dispatchers.IO) {
                        store.playlist("liked")
                    }
                    val existingIds = withContext(Dispatchers.IO) {
                        store.playlistTracks("liked").map { "ytm:${it.id}" }
                    }
                    val unchanged = existingLiked != null && existingIds == likedKeys
                    playlists + DesktopPlaylist(
                        id = "liked",
                        name = "Liked Songs",
                        trackIds = liked.map { it.id },
                        streamed = liked.map {
                            DesktopStreamed(
                                id = it.id,
                                title = it.title,
                                artist = it.artist,
                                album = it.album,
                                duration = it.duration.takeIf { d -> d > 0.0 },
                                cover = it.cover,
                            )
                        },
                        createdAt = existingLiked?.createdAt ?: 0L,
                        updatedAt = existingLiked?.takeIf { unchanged }?.updatedAt
                            ?: System.currentTimeMillis(),
                    )
                } else {
                    playlists
                }


                val protected = if (likedFailed) setOf("liked") else emptySet()
                withContext(Dispatchers.IO) {
                    store.replaceDesktopPlaylists(
                        syncLists,
                        protected,
                        removeMissing = playlistsResult.isSuccess,
                    )
                    for (pl in playlists) {
                        if (!pl.hasCover) continue
                        val dest = store.coverFile("playlist-${pl.id}", "jpg")
                        if (runCatching { desktop.downloadPlaylistCover(pl.id, dest) }.getOrDefault(false)) {
                            store.setPlaylistCover(pl.id, dest.absolutePath)
                        }
                    }
                }
                refreshStore()
                val likedNote = if (liked.isNotEmpty()) " and liked songs" else ""
                val playlistNote = if (syncLists.isNotEmpty()) ", ${syncLists.size} playlists" else ""
                val streamedNote = when {
                    streamedDone > 0 && streamedFailed > 0 -> ", $streamedDone streamed saved ($streamedFailed failed)"
                    streamedDone > 0 -> ", $streamedDone streamed saved"
                    streamedFailed > 0 -> ", $streamedFailed streamed failed"
                    else -> ""
                }
                notice = when {
                    catalog.isEmpty() && syncLists.isEmpty() && missingStreamed.isEmpty() -> "The desktop has nothing to share"
                    toFetch.isEmpty() && missingStreamed.isEmpty() -> "Already up to date — ${catalog.size} songs$playlistNote$likedNote"
                    toFetch.isEmpty() -> "Synced $streamedDone streamed tracks$playlistNote$likedNote$streamedNote"
                    failed > 0 -> "$done of ${toFetch.size} songs came over, $failed failed — tap Sync to retry$playlistNote$likedNote$streamedNote"
                    else -> "$done new songs came over$playlistNote$likedNote$streamedNote"
                }
            } catch (error: Exception) {
                if (desktopAuthFailure(error)) {
                    desktop.address = ""
                    desktop.token = ""
                    desktop.fingerprint = ""
                    desktopOnline = null
                    notice = "The desktop forgot this phone — pair it again with the QR code."
                } else {
                    desktopOnline = false
                    notice = friendly(error)
                }
            } finally {
                syncing = false
                _syncProgress.value = 0f
                syncStage = "Syncing library"
                measureDownloads()
            }
        }
    }

    fun saveDisplayName(value: String) {
        val clipped = value.trim().take(32)
        if (clipped == displayName) return
        displayName = clipped
        settings.displayName = clipped
    }

    fun rollNickname() {
        nickname = randomNickname()
        settings.nickname = nickname
    }

    fun setAccent(color: androidx.compose.ui.graphics.Color) {
        Accent.set(color)
        settings.accent = color.toArgb()
        settings.accentSet = true
    }

    private fun measureDownloads() {
        safeLaunch {
            val bytes = withContext(Dispatchers.IO) {
                val audioDir = java.io.File(getApplication<Application>().filesDir, "music/audio")
                val coversDir = java.io.File(getApplication<Application>().filesDir, "music/covers")
                val partCutoff = System.currentTimeMillis() - 30 * 60_000L
                val sweepAllowed = !syncing && cachingTracks.isEmpty()
                if (sweepAllowed) {
                    for (dir in listOf(audioDir, coversDir)) {
                        dir.listFiles()?.forEach { file ->
                            if (file.name.endsWith(".part") && file.lastModified() < partCutoff) {
                                file.delete()
                            }
                        }
                    }
                }
                audioDir.listFiles()?.sumOf { it.length() } ?: 0L
            }
            val megabytes = bytes / (1024.0 * 1024.0)
            _downloadedSize.value = if (bytes > 1024L * 1024L) {
                String.format("%.1f MB", megabytes)
            } else {
                "${bytes / 1024} KB"
            }
        }
    }

    fun clearDownloads() {
        if (clearingDownloads) return
        clearingDownloads = true
        offlineDownloadGeneration += 1
        safeLaunch {
            try {
                val (freed, failedDeletes) = offlineDownloadsMutex.withLock {
                    withContext(Dispatchers.IO) {
                        store.clearAudio()
                        store.clearCovers()
                        val music = java.io.File(getApplication<Application>().filesDir, "music")
                        var total = 0L
                        var failed = 0
                        for (folder in listOf("audio", "covers")) {
                            java.io.File(music, folder).listFiles()?.forEach { file ->
                                val length = file.length()
                                if (file.delete()) total += length else failed += 1
                            }
                        }
                        total to failed
                    }
                }
                measureDownloads()
                refreshStore()
                val megabytes = freed / (1024.0 * 1024.0)
                notice = if (failedDeletes > 0) {
                    "Downloads removed ($failedDeletes file(s) could not be deleted)"
                } else if (megabytes >= 1.0) {
                    String.format("Downloads removed — freed %.1f MB", megabytes)
                } else {
                    "Downloads removed"
                }
            } finally {
                clearingDownloads = false
            }
        }
    }

    fun checkForUpdate() {
        if (updateBusy) return
        safeLaunch {
            updateBusy = true
            try {
                val (name, build) = updater.installedVersion()
                _installedVersion.value = name.ifEmpty { "$build" }
                val found = updater.check()
                if (found == null) {
                    notice = "Could not reach the releases"
                } else if (!AppUpdate.isNewer(name, build, found, updater.abi())) {
                    notice = "You are on the latest build"
                    _update.value = null
                } else {
                    if (stagedBuild != found.build) {
                        updateFile = null
                        updateDownloaded = false
                    }
                    _update.value = found
                }
            } catch (error: Exception) {
                notice = friendly(error)
            } finally {
                updateBusy = false
            }
        }
    }

    fun downloadUpdate() {
        val found = _update.value ?: return
        if (updateBusy) return
        safeLaunch {
            updateBusy = true
            updateFile = null
            updateDownloaded = false
            try {
                val url = updater.urlFor(found)
                if (url == null) {
                    notice = "There is no build for this phone"
                    return@safeLaunch
                }
                updateFile = updater.download(url) { value -> updateProgress = value }
                updateDownloaded = true
                stagedBuild = found.build
            } catch (error: Exception) {
                java.io.File(getApplication<Application>().filesDir, "updates/vynl-update.apk").delete()
                updateFile = null
                updateDownloaded = false
                stagedBuild = null
                notice = friendly(error)
            } finally {
                updateBusy = false
                updateProgress = 0f
            }
        }
    }

    fun installUpdate() {
        if (updateBusy) return
        val file = updateFile ?: return
        if (!updater.canInstall()) {
            updater.installSettingsIntent().addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                .let { intent ->
                    getApplication<Application>().startActivity(intent)
                }
            notice = "Allow Vynl to install apps, then try again."
            return
        }
        if (!updater.canInstallTrusted(file)) {
            updateFile?.delete()
            updateFile = null
            updateDownloaded = false
            stagedBuild = null
            notice = "That update could not be trusted — download it again from Vynl."
            return
        }
        if (!updater.install(file)) {
            notice = "Could not open the installer."
        }
    }

    fun selectTab(index: Int) {
        tab = index
        if (index == 3 && !mixLoading && mixError == null &&
            (_mix.value.isEmpty() || System.currentTimeMillis() - mixLoadedAt >= MIX_REFRESH_MS)
        ) {
            loadMix()
        }
    }

    fun dismissNotice() {
        notice = null
    }

    fun toggleLyrics() {
        val track = player.state.value.track ?: return
        lyricsOpen = !lyricsOpen
        if (lyricsOpen && lyricsTrackId != track.id) {
            loadLyrics(track)
        } else if (lyricsOpen && _lyrics.value == null && lyricsStatus == LyricsStatus.Failed) {
            loadLyrics(track)
        }
    }

    fun ensureLyrics(track: CatalogueTrack) {
        if (lyricsTrackId == track.id) return
        lyricsTrackId = track.id
        loadLyrics(track)
    }

    fun retryLyrics() {
        val track = player.state.value.track ?: return
        lyricsTrackId = track.id
        loadLyrics(track)
    }

    private fun loadLyrics(track: CatalogueTrack) {
        val generation = ++lyricsGeneration
        _lyrics.value = null
        lyricsStatus = LyricsStatus.Loading
        lyricsAvailable = false
        safeLaunch {
            try {
                val stored = withContext(Dispatchers.IO) { store.findPrivateTrack(track.id)?.lyrics }
                val result = if (!stored.isNullOrBlank()) {
                    Lyrics.parse(if (stored.contains("<tt")) "ttml" else "lrc", stored)
                } else {
                    repository.lyrics(track)
                }
                if (lyricsTrackId != track.id || generation != lyricsGeneration) return@safeLaunch
                _lyrics.value = result
                val useful = result.hasDisplayable
                lyricsStatus = if (useful) LyricsStatus.Ready else LyricsStatus.Missing
                lyricsAvailable = useful
            } catch (error: Exception) {
                if (lyricsTrackId != track.id || generation != lyricsGeneration) return@safeLaunch
                _lyrics.value = null
                lyricsStatus = LyricsStatus.Failed
                lyricsAvailable = false
            }
        }
    }

    fun refreshMix() = loadMix()

    private var mixGeneration = 0

    private fun loadMix() {
        val generation = ++mixGeneration
        safeLaunch {
            mixLoading = true
            mixError = null
            try {
                val previous = _mix.value
                val seeds = _library.value.shuffled().take(6).map { it.id }
                val fresh = repository.taste(seeds)
                if (generation != mixGeneration) return@safeLaunch
                val kept = previous.shuffled().take(30)
                val keptIds = kept.map { it.id }.toSet()
                val merged = if (previous.isEmpty()) {
                    fresh
                } else {
                    (kept + fresh.filter { it.id !in keptIds }.take(60 - kept.size)).shuffled()
                }
                _mix.value = merged
                mixLoadedAt = System.currentTimeMillis()
                withContext(Dispatchers.IO) {
                    runCatching {
                        java.io.File(getApplication<Application>().filesDir, "mix.json")
                            .writeText(mixToJson(merged))
                    }
                }
            } catch (error: Exception) {
                if (generation != mixGeneration) return@safeLaunch
                mixError = friendly(error)
            } finally {
                if (generation == mixGeneration) {
                    mixLoading = false
                }
            }
        }
    }

    private var browseGeneration = 0

    fun browse(query: String) {
        browseQuery = query
        val generation = ++browseGeneration
        if (query.isBlank()) {
            _results.value = null
            browseError = null
            browseSearching = false
            return
        }
        safeLaunch {
            browseSearching = true
            browseError = null
            try {
                val found = repository.search(query)
                if (generation != browseGeneration) return@safeLaunch
                _results.value = found
            } catch (error: Exception) {
                if (generation != browseGeneration) return@safeLaunch
                browseError = friendly(error)
            } finally {
                if (generation == browseGeneration) browseSearching = false
            }
        }
    }

    private fun beginDetail(kind: String, id: String, title: String, subtitle: String?, cover: String?): Int {
        detailKind = kind
        detailId = id
        detailTitle = title
        detailSubtitle = subtitle ?: "Loading"
        detailCover = cover
        detailTracks = emptyList()
        detailContinuation = null
        detailError = null
        detailLoading = true
        return ++detailGeneration
    }

    fun openAlbum(id: String, title: String = "Album", artist: String? = null, cover: String? = null) {
        val generation = beginDetail("album", id, title, artist, cover)
        safeLaunch {
            try {
                val detail: CatalogueAlbumDetail = repository.album(id)
                if (generation != detailGeneration) return@safeLaunch
                detailTitle = detail.album.title
                detailSubtitle = detail.album.artist
                detailCover = detail.album.cover
                detailTracks = detail.tracks
            } catch (error: Exception) {
                if (generation == detailGeneration) detailError = friendly(error)
            } finally {
                if (generation == detailGeneration) detailLoading = false
            }
        }
    }

    fun openArtist(id: String, name: String = "Artist", cover: String? = null) {
        val generation = beginDetail("artist", id, name, null, cover)
        safeLaunch {
            try {
                val detail: CatalogueArtistDetail = repository.artist(id)
                if (generation != detailGeneration) return@safeLaunch
                detailTitle = detail.name
                detailSubtitle = "${detail.topTracks.size} songs"
                detailCover = detail.cover
                detailTracks = detail.topTracks
            } catch (error: Exception) {
                if (generation == detailGeneration) detailError = friendly(error)
            } finally {
                if (generation == detailGeneration) detailLoading = false
            }
        }
    }

    fun openPlaylist(id: String, title: String = "Playlist", author: String? = null, cover: String? = null) {
        val generation = beginDetail("playlist", id, title, author, cover)
        safeLaunch {
            try {
                val detail: CataloguePlaylistDetail = repository.playlist(id)
                if (generation != detailGeneration) return@safeLaunch
                detailTitle = detail.playlist.title
                detailSubtitle = detail.playlist.author ?: "Playlist"
                detailCover = detail.playlist.cover
                detailTracks = detail.tracks
                detailContinuation = detail.continuation
            } catch (error: Exception) {
                if (generation == detailGeneration) detailError = friendly(error)
            } finally {
                if (generation == detailGeneration) detailLoading = false
            }
        }
    }

    fun loadMorePlaylist() {
        val generation = detailGeneration
        val token = detailContinuation ?: return
        if (detailLoading || detailKind != "playlist") return
        detailLoading = true
        detailError = null
        safeLaunch {
            try {
                val page = repository.playlistPage(token)
                if (generation != detailGeneration) return@safeLaunch
                detailTracks = detailTracks + page.tracks
                detailContinuation = page.continuation
            } catch (error: Exception) {
                if (generation == detailGeneration) detailError = friendly(error)
            } finally {
                if (generation == detailGeneration) detailLoading = false
            }
        }
    }

    fun retryDetail() {
        if (detailContinuation != null) {
            loadMorePlaylist()
            return
        }
        val id = detailId ?: return
        when (detailKind) {
            "album" -> openAlbum(id, detailTitle ?: "Album", detailSubtitle, detailCover)
            "artist" -> openArtist(id, detailTitle ?: "Artist", detailCover)
            "playlist" -> openPlaylist(id, detailTitle ?: "Playlist", detailSubtitle, detailCover)
        }
    }

    fun closeDetail() {
        detailGeneration += 1
        detailKind = null
        detailId = null
        detailTitle = null
        detailSubtitle = null
        detailCover = null
        detailTracks = emptyList()
        detailContinuation = null
        detailError = null
        detailLoading = false
    }

    fun refreshStore() {
        safeLaunch {
            val openId = openPlaylistId
            data class Snap(
                val library: List<LocalTrack>,
                val playlists: List<LocalPlaylist>,
                val covers: Map<String, List<Pair<String?, String?>>>,
                val openTracks: List<LocalTrack>?,
            )
            val snap = withContext(Dispatchers.IO) {
                Snap(
                    library = store.tracks(),
                    playlists = store.playlists(),
                    covers = store.playlistCovers(),
                    openTracks = if (openId != null) store.playlistTracks(openId) else null,
                )
            }
            _library.value = snap.library
            _playlists.value = snap.playlists
            playlistCovers.value = snap.covers
            if (snap.openTracks != null) _playlistTracks.value = snap.openTracks
        }
    }

    fun openActions(track: CatalogueTrack) {
        actionsTrack = track
    }

    fun closeActions() {
        actionsTrack = null
    }

    fun openPlaylistPicker(track: CatalogueTrack) {
        actionsTrack = null
        playlistPickerFor = track
    }

    fun closePlaylistPicker() {
        playlistPickerFor = null
    }

    fun addToPlaylist(playlistId: String, track: CatalogueTrack) {
        safeLaunch {
            withContext(Dispatchers.IO) { store.addToPlaylist(playlistId, track) }
            closePlaylistPicker()
            refreshStore()
            notice = "Added to ${_playlists.value.firstOrNull { it.id == playlistId }?.name ?: "the playlist"}"
            cacheTrackForOffline(track)
        }
    }

    private fun cacheTrackForOffline(track: CatalogueTrack, notify: Boolean = false) {
        if (clearingDownloads) return
        val generation = offlineDownloadGeneration
        if (!cachingTracks.add(track.id)) {
            if (notify) notice = "Already downloading ${track.title}"
            return
        }
        safeLaunch {
            offlineDownloadsMutex.withLock {
                try {
                    if (clearingDownloads || generation != offlineDownloadGeneration) return@withLock
                    val existing = withContext(Dispatchers.IO) { store.findPrivateTrack(track.id) }
                    val cached = existing?.audioPath?.takeIf { it.isNotEmpty() }
                    val hasFile = cached != null &&
                        withContext(Dispatchers.IO) { java.io.File(cached).exists() }
                    if (hasFile) {
                        if (notify) notice = "Already downloaded"
                        return@withLock
                    }
                    val audio = downloader.audio(track) { }
                    val cover = downloader.cover(track)
                    withContext(Dispatchers.IO) {
                        store.addTrack(track)
                        store.setAudioPath(track.id, audio)
                        if (cover != null) store.setCoverPath(track.id, cover)
                    }
                    refreshStore()
                    measureDownloads()
                    if (notify) notice = "Downloaded ${track.title}"
                } catch (error: Exception) {
                    notice = "Could not download ${track.title}"
                } finally {
                    cachingTracks.remove(track.id)
                }
            }
        }
    }

    fun isDownloaded(id: String): Boolean =
        _library.value.any { it.id == id && !it.audioPath.isNullOrEmpty() && java.io.File(it.audioPath).exists() }

    fun downloadTrackForOffline(track: CatalogueTrack) {
        if (track.id.isBlank()) return
        if (isDownloaded(track.id)) {
            notice = "Already downloaded"
            return
        }
        notice = "Downloading ${track.title}"
        cacheTrackForOffline(track, notify = true)
    }

    fun downloadOpenPlaylist() {
        val id = openPlaylistId ?: return
        safeLaunch {
            val tracks = withContext(Dispatchers.IO) { store.playlistTracks(id) }
            val missing = tracks.filter { track ->
                track.audioPath.isNullOrEmpty() || !java.io.File(track.audioPath).exists()
            }
            if (missing.isEmpty()) {
                notice = "Everything here is already offline-ready"
                return@safeLaunch
            }
            notice = if (missing.size == 1) {
                "Caching 1 song for offline"
            } else {
                "Caching ${missing.size} songs for offline"
            }
            missing.forEach { cacheTrackForOffline(it.toCatalogue()) }
        }
    }

    fun createPlaylist(name: String, track: CatalogueTrack?) {
        safeLaunch {
            val id = withContext(Dispatchers.IO) { store.createPlaylist(name) }
            if (track != null) {
                withContext(Dispatchers.IO) { store.addToPlaylist(id, track) }
                cacheTrackForOffline(track)
            }
            closePlaylistPicker()
            refreshStore()
            notice = "Playlist created"
        }
    }

    fun deletePlaylist(id: String) {
        safeLaunch {
            val tracks = withContext(Dispatchers.IO) { store.playlistTracks(id) }
            withContext(Dispatchers.IO) {
                store.deletePlaylist(id)
                tracks.forEach { store.deleteTrack(it.id) }
            }
            withContext(Dispatchers.IO) {
                tracks.forEach { t ->
                    listOfNotNull(t.audioPath, t.coverPath).forEach { path ->
                        runCatching { java.io.File(path).takeIf { it.isFile }?.delete() }
                    }
                }
            }
            if (openPlaylistId == id) {
                openPlaylistId = null
                _playlistTracks.value = emptyList()
            }
            measureDownloads()
            refreshStore()
            notice = "Playlist deleted"
        }
    }

    fun removeFromPlaylist(playlistId: String, trackId: String) {
        if (playlistId.isBlank()) return
        safeLaunch {
            withContext(Dispatchers.IO) { store.removeFromPlaylist(playlistId, trackId) }
            openPlaylistId?.let { id ->
                if (id == playlistId) {
                    _playlistTracks.value = withContext(Dispatchers.IO) { store.playlistTracks(id) }
                }
            }
            refreshStore()
            notice = "Removed from playlist"
        }
    }

    fun removeFromLibrary(track: LocalTrack) {
        safeLaunch {
            val affected = withContext(Dispatchers.IO) { store.deleteTrack(track.id) }
            withContext(Dispatchers.IO) {
                listOfNotNull(track.audioPath, track.coverPath).forEach { path ->
                    runCatching { java.io.File(path).takeIf { it.isFile }?.delete() }
                }
            }
            openPlaylistId?.let { id ->
                _playlistTracks.value = withContext(Dispatchers.IO) { store.playlistTracks(id) }
            }
            measureDownloads()
            refreshStore()
            notice = "Removed from library"
        }
    }

    fun openLocalPlaylist(id: String) {
        openPlaylistId = id
        safeLaunch {
            _playlistTracks.value = withContext(Dispatchers.IO) { store.playlistTracks(id) }
        }
    }

    fun clearLocalPlaylist() {
        openPlaylistId = null
        _playlistTracks.value = emptyList()
    }

    fun playLocal(tracks: List<LocalTrack>, index: Int) {
        if (tracks.isEmpty()) return
        val catalogue = tracks.map { it.toCatalogue() }
        val files = tracks.mapNotNull { track ->
            track.audioPath?.takeIf { it.isNotEmpty() }?.let { track.id to it }
        }.toMap()
        player.play(catalogue, index.coerceIn(0, catalogue.lastIndex), files)
    }

    fun playLocalShuffled(tracks: List<LocalTrack>) {
        if (tracks.isEmpty()) return
        val shuffled = tracks.shuffled()
        player.play(shuffled.map { it.toCatalogue() }, 0, shuffled.mapNotNull { track ->
            track.audioPath?.takeIf { it.isNotEmpty() }?.let { track.id to it }
        }.toMap())
    }

    override fun onCleared() {
        player.release()
        super.onCleared()
    }

    private fun friendly(error: Exception): String {
        val raw = error.message.orEmpty()
        if (raw.isBlank()) return "something went wrong"
        if (raw.contains("desktop returned", ignoreCase = true) || raw.contains("failed connect", ignoreCase = true)) {
            return "the desktop did not answer"
        }
        val at = raw.indexOf("http")
        if (at >= 0) return "the catalogue did not answer"
        return raw.take(160)
    }

    private fun desktopAuthFailure(error: Throwable): Boolean =
        generateSequence(error) { it.cause }.any { cause ->
            cause is DesktopHttpException && (cause.code == 401 || cause.code == 403)
        }

    companion object {
        private const val MIX_REFRESH_MS = 10 * 60_000
    }
}

