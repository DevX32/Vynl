use std::collections::HashSet;
use std::sync::Arc;

use vynlmusic::{Album, AlbumKind, Playlist as YtPlaylist, Track, YtMusic};

use crate::types::{
    CatalogueAlbum, CatalogueAlbumDetail, CatalogueAlbumRef, CatalogueArtist, CatalogueArtistRef,
    CatalogueArtistResult, CataloguePlaylist, CataloguePlaylistDetail, CataloguePlaylistPage,
    CatalogueSearchResults, CatalogueTrack,
};

pub const SEARCH_LIMIT: usize = 20;
pub const TASTE_LIMIT: usize = 60;
pub const TASTE_SEEDS: usize = 6;

#[derive(Debug, Clone)]
pub struct CatalogueStream {
    pub url: String,
    pub mime: String,
}

pub fn catalogue_error(context: &str, error: impl std::fmt::Display) -> String {
    let detail = error.to_string();
    let detail = detail
        .rsplit_once(" -> ")
        .map(|(_, tail)| tail.trim().to_string())
        .unwrap_or(detail);
    if detail.is_empty() {
        return format!("{context} failed");
    }
    format!("{context} failed: {detail}")
}

fn ensure_search_categories_available(errors: [Option<String>; 3]) -> Result<(), String> {
    let errors: Vec<_> = errors.into_iter().flatten().collect();
    if errors.len() == 3 {
        return Err(format!("catalogue search failed: {}", errors.join("; ")));
    }
    for error in errors {
        eprintln!("catalogue search partial failure: {error}");
    }
    Ok(())
}

pub struct CatalogueClient {
    vynlmusic: Arc<YtMusic>,
}

impl CatalogueClient {
    pub fn new() -> Self {
        Self {
            vynlmusic: Arc::new(YtMusic::anonymous()),
        }
    }

    pub fn with_client(vynlmusic: Arc<YtMusic>) -> Self {
        Self { vynlmusic }
    }

    pub async fn search(&self, query: &str) -> Result<CatalogueSearchResults, String> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(CatalogueSearchResults {
                songs: Vec::new(),
                albums: Vec::new(),
                playlists: Vec::new(),
                artists: Vec::new(),
            });
        }

        let (songs, albums, playlists) = tokio::join!(
            self.vynlmusic.search_songs(query),
            self.vynlmusic.search_albums(query),
            self.vynlmusic.search_playlists(query),
        );
        let songs = songs.map_err(|e| catalogue_error("song search", e));
        let albums = albums.map_err(|e| catalogue_error("album search", e));
        let playlists = playlists.map_err(|e| catalogue_error("playlist search", e));
        ensure_search_categories_available([
            songs.as_ref().err().cloned(),
            albums.as_ref().err().cloned(),
            playlists.as_ref().err().cloned(),
        ])?;

        let song_tracks = songs.unwrap_or_default();
        let artists = artist_results(&song_tracks);
        Ok(CatalogueSearchResults {
            songs: song_tracks
                .iter()
                .filter_map(track_dto)
                .take(SEARCH_LIMIT)
                .collect(),
            albums: albums
                .unwrap_or_default()
                .into_iter()
                .take(SEARCH_LIMIT)
                .map(|album| album_dto(&album))
                .collect(),
            playlists: playlists
                .unwrap_or_default()
                .into_iter()
                .take(SEARCH_LIMIT)
                .map(|playlist| playlist_dto(&playlist))
                .collect(),
            artists,
        })
    }

    pub async fn album(&self, browse_id: &str) -> Result<CatalogueAlbumDetail, String> {
        let detail = self
            .vynlmusic
            .album(browse_id)
            .await
            .map_err(|e| catalogue_error("album lookup", e))?;
        Ok(CatalogueAlbumDetail {
            album: album_dto(&detail.album),
            description: detail.description,
            duration_text: detail.duration_text,
            tracks: detail.tracks.iter().filter_map(track_dto).collect(),
        })
    }

    pub async fn artist(&self, browse_id: &str) -> Result<CatalogueArtist, String> {
        let artist = self
            .vynlmusic
            .artist(browse_id)
            .await
            .map_err(|e| catalogue_error("artist lookup", e))?;
        Ok(CatalogueArtist {
            id: artist.browse_id,
            name: artist.name,
            description: artist.description,
            subscribers: artist.subscribers,
            cover: cover_of(&artist.thumbnails),
            top_tracks: artist.top_tracks.iter().filter_map(track_dto).collect(),
            albums: artist.albums.iter().map(album_dto).collect(),
            singles: artist.singles.iter().map(album_dto).collect(),
        })
    }

    pub async fn playlist(&self, playlist_id: &str) -> Result<CataloguePlaylistDetail, String> {
        let detail = self
            .vynlmusic
            .playlist_page(playlist_id)
            .await
            .map_err(|e| catalogue_error("playlist lookup", e))?;
        Ok(CataloguePlaylistDetail {
            playlist: playlist_dto(&detail.playlist),
            tracks: detail.tracks.iter().filter_map(track_dto).collect(),
            continuation: detail.continuation,
        })
    }

    pub async fn playlist_page(&self, token: &str) -> Result<CataloguePlaylistPage, String> {
        let page = self
            .vynlmusic
            .playlist_continuation(token)
            .await
            .map_err(|e| catalogue_error("playlist page", e))?;
        Ok(CataloguePlaylistPage {
            tracks: page.tracks.iter().filter_map(track_dto).collect(),
            continuation: page.continuation,
        })
    }

    pub async fn stream(&self, video_id: &str) -> Result<CatalogueStream, String> {
        let format = self
            .vynlmusic
            .best_audio(video_id)
            .await
            .map_err(|e| catalogue_error("stream lookup", e))?;
        Ok(CatalogueStream {
            url: format.url,
            mime: format.mime,
        })
    }

    pub async fn taste(&self, seeds: &[String]) -> Result<Vec<CatalogueTrack>, String> {
        let mut seen_seeds = HashSet::new();
        let seeds: Vec<String> = seeds
            .iter()
            .map(|seed| seed.trim().to_string())
            .filter(|seed| !seed.is_empty() && seen_seeds.insert(seed.clone()))
            .take(TASTE_SEEDS)
            .collect();
        if seeds.is_empty() {
            return Ok(Vec::new());
        }

        let mut tasks = Vec::new();
        for seed in &seeds {
            let client = self.vynlmusic.clone();
            let seed = seed.clone();
            tasks.push(tokio::spawn(async move { client.track_radio(&seed).await }));
        }

        let mut lists: Vec<Vec<Track>> = Vec::new();
        for task in tasks {
            match task.await {
                Ok(Ok(tracks)) => lists.push(tracks),
                Ok(Err(error)) => eprintln!("taste radio failed: {error:#}"),
                Err(error) => eprintln!("taste radio task failed: {error}"),
            }
        }
        if lists.is_empty() {
            return Err("could not build your mix".into());
        }

        let seed_ids: HashSet<&str> = seeds.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        let mut songs = Vec::new();
        let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
        'outer: for index in 0..longest {
            for list in &lists {
                let Some(track) = list.get(index) else {
                    continue;
                };
                let Some(video_id) = track.video_id.as_deref() else {
                    continue;
                };
                if seed_ids.contains(video_id) || !seen.insert(video_id.to_string()) {
                    continue;
                }
                if let Some(dto) = track_dto(track) {
                    songs.push(dto);
                    if songs.len() >= TASTE_LIMIT {
                        break 'outer;
                    }
                }
            }
        }

        if songs.is_empty() {
            return Err("could not build your mix".into());
        }
        Ok(songs)
    }
}

fn artist_results(tracks: &[Track]) -> Vec<CatalogueArtistResult> {
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for track in tracks {
        for artist in &track.artists {
            let Some(id) = artist.id.as_deref().filter(|_| !artist.channel) else {
                continue;
            };
            if seen.insert(id.to_string()) {
                results.push(CatalogueArtistResult {
                    id: id.to_string(),
                    name: artist.name.clone(),
                    cover: cover_of(&track.thumbnails),
                });
                if results.len() == SEARCH_LIMIT {
                    return results;
                }
            }
        }
    }
    results
}

impl Default for CatalogueClient {
    fn default() -> Self {
        Self::new()
    }
}

pub fn cover_of(thumbnails: &[vynlmusic::Thumbnail]) -> Option<String> {
    vynlmusic::best_thumbnail(thumbnails).map(|thumbnail| normalize_cover_url(&thumbnail.url))
}

pub fn normalize_cover_url(url: &str) -> String {
    fn digits(url: &str, start: usize) -> (usize, usize) {
        let bytes = url.as_bytes();
        let mut end = start;
        while bytes.get(end).is_some_and(|b| b.is_ascii_digit()) {
            end += 1;
        }
        (start, end)
    }

    let url = url.trim();
    let Some(start) = url.find("=w") else {
        return url.to_string();
    };

    let (w_start, w_end) = digits(url, start + 2);
    let Ok(width) = url[w_start..w_end].parse::<u64>() else {
        return url.to_string();
    };
    if w_end == w_start || !url[w_end..].starts_with("-h") {
        return url.to_string();
    }

    let (h_start, h_end) = digits(url, w_end + 2);
    let Ok(height) = url[h_start..h_end].parse::<u64>() else {
        return url.to_string();
    };
    if h_end == h_start {
        return url.to_string();
    }

    let mut params: Vec<&str> = Vec::new();
    for part in url[h_end..].split('-') {
        if !part.is_empty() && !params.contains(&part) {
            params.push(part);
        }
    }

    let new_width = width.max(512);
    let new_height = height.max(512);
    if new_width == width
        && new_height == height
        && params.len() == url[h_end..].matches('-').count()
    {
        return url.to_string();
    }

    let mut out = String::with_capacity(url.len() + 16);
    out.push_str(&url[..start]);
    out.push_str(&format!("=w{new_width}-h{new_height}"));
    for param in params {
        out.push('-');
        out.push_str(param);
    }
    out
}

pub fn artist_names(artists: &[vynlmusic::ArtistRef]) -> String {
    artists
        .iter()
        .map(|artist| artist.name.trim())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn artist_refs(artists: &[vynlmusic::ArtistRef]) -> Vec<CatalogueArtistRef> {
    artists
        .iter()
        .map(|artist| CatalogueArtistRef {
            name: artist.name.clone(),
            id: artist.id.clone(),
        })
        .collect()
}

pub fn track_dto(track: &Track) -> Option<CatalogueTrack> {
    let id = track.video_id.clone()?;
    if id.is_empty() {
        return None;
    }
    Some(CatalogueTrack {
        id,
        title: track.title.clone(),
        artist: artist_names(&track.artists),
        artists: artist_refs(&track.artists),
        album: track.album.as_ref().map(|album| CatalogueAlbumRef {
            name: album.name.clone(),
            id: album.id.clone(),
        }),
        duration: track.duration.map(|d| d.as_secs_f64()),
        cover: cover_of(&track.thumbnails),
        explicit: track.explicit,
    })
}

pub fn album_kind(kind: AlbumKind) -> &'static str {
    match kind {
        AlbumKind::Album => "album",
        AlbumKind::Single => "single",
        AlbumKind::Ep => "ep",
        AlbumKind::Compilation => "compilation",
    }
}

pub fn album_dto(album: &Album) -> CatalogueAlbum {
    CatalogueAlbum {
        id: album.browse_id.clone(),
        playlist_id: album.playlist_id.clone(),
        title: album.title.clone(),
        artist: artist_names(&album.artists),
        artists: artist_refs(&album.artists),
        kind: album_kind(album.kind).to_string(),
        year: album.year,
        track_count: album.track_count,
        cover: cover_of(&album.thumbnails),
    }
}

pub fn playlist_dto(playlist: &YtPlaylist) -> CataloguePlaylist {
    CataloguePlaylist {
        id: playlist.id.clone(),
        title: playlist.title.clone(),
        author: playlist.author.clone(),
        track_count: playlist.track_count,
        cover: cover_of(&playlist.thumbnails),
    }
}
