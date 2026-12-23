package com.vynl.mobile.data

import com.vynl.mobile.CatalogueBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

class CatalogueRepository {

    private fun nativeCall(block: () -> String): String =
        runCatching(block)
            .onFailure { error ->
                android.util.Log.w("Vynl", "catalogue native call failed", error)
            }
            .getOrElse { """{"error":"catalogue unavailable"}""" }

    private fun JSONObject.requireOk() {
        val error = optStringOrNull("error")
        if (!error.isNullOrBlank()) throw java.io.IOException(error)
    }

    suspend fun search(query: String): CatalogueResults = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativeSearch(query) })
        body.requireOk()
        CatalogueResults(
            songs = parseTracks(body.optJSONArray("songs")),
            albums = parseAlbums(body.optJSONArray("albums")),
            playlists = parsePlaylists(body.optJSONArray("playlists")),
            artists = parseArtistResults(body.optJSONArray("artists")),
        )
    }

    suspend fun album(id: String): CatalogueAlbumDetail = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativeAlbum(id) })
        body.requireOk()
        val album = body.optJSONObject("album") ?: JSONObject()
        CatalogueAlbumDetail(
            album = parseAlbum(album),
            description = body.optStringOrNull("description"),
            tracks = parseTracks(body.optJSONArray("tracks")),
        )
    }

    suspend fun artist(id: String): CatalogueArtistDetail = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativeArtist(id) })
        body.requireOk()
        CatalogueArtistDetail(
            id = body.optString("id", ""),
            name = body.optString("name", "Unknown"),
            description = body.optStringOrNull("description"),
            cover = body.optStringOrNull("cover"),
            topTracks = parseTracks(body.optJSONArray("topTracks")),
            albums = parseAlbums(body.optJSONArray("albums")),
        )
    }

    suspend fun playlist(id: String): CataloguePlaylistDetail = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativePlaylist(id) })
        body.requireOk()
        val playlist = body.optJSONObject("playlist") ?: JSONObject()
        CataloguePlaylistDetail(
            playlist = parsePlaylist(playlist),
            tracks = parseTracks(body.optJSONArray("tracks")),
            continuation = body.optStringOrNull("continuation"),
        )
    }

    suspend fun playlistPage(token: String): CataloguePlaylistPage = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativePlaylistPage(token) })
        body.requireOk()
        CataloguePlaylistPage(
            tracks = parseTracks(body.optJSONArray("tracks")),
            continuation = body.optStringOrNull("continuation"),
        )
    }

    suspend fun stream(id: String): StreamAddress = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativeStream(id) })
        body.requireOk()
        StreamAddress(
            url = body.optString("url", ""),
            mime = body.optString("mime", ""),
        )
    }

    suspend fun taste(seeds: List<String>): List<CatalogueTrack> = withContext(Dispatchers.IO) {
        val body = JSONObject(nativeCall { CatalogueBridge.nativeTaste(JSONArray(seeds).toString()) })
        body.requireOk()
        parseTracks(body.optJSONArray("tracks"))
    }

    suspend fun lyrics(track: CatalogueTrack): Lyrics = withContext(Dispatchers.IO) {
        val lookup = JSONObject().apply {
            put("title", track.title)
            put("artist", track.artist)
            put("album", track.album ?: "")
            put("duration", track.duration)
        }
        val body = JSONObject(nativeCall { CatalogueBridge.nativeLyrics(lookup.toString()) })
        val kind = body.optString("kind", "")
        if (kind.isBlank()) throw java.io.IOException("lyrics lookup failed")
        Lyrics.parse(kind, body.optString("text", ""))
    }
}
