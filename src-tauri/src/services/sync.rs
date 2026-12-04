use std::path::{Path, PathBuf};
use std::sync::{Mutex as StdMutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::catalogue::types::{CatalogueAlbumRef, CatalogueArtistRef, CatalogueTrack};
use crate::commands::types::Playlist;
use crate::services::{playlists, util};

pub const LIKED_PLAYLIST_ID: &str = "liked";
pub const NO_REMOTE_STATE: &str = "No cloud sync state found";

const SUPABASE_URL: &str = match option_env!("SUPABASE_URL") {
    Some(value) => value,
    None => "",
};
const SUPABASE_ANON_KEY: &str = match option_env!("SUPABASE_ANON_KEY") {
    Some(value) => value,
    None => "",
};
const AUTH_REDIRECT_URL: &str = match option_env!("AUTH_REDIRECT_URL") {
    Some(value) => value,
    None => "",
};
const SESSION_DIR: &str = "cloud";
const SESSION_FILE: &str = "session.json";
const SYNC_META_FILE: &str = "sync-meta.json";
const SUPPORTED_SYNC_VERSION: u32 = 2;

fn sync_enabled() -> bool {
    !base_url().is_empty() && !anon_key().is_empty()
}

pub(crate) fn base_url() -> &'static str {
    SUPABASE_URL.trim().trim_end_matches('/')
}

pub(crate) fn anon_key() -> &'static str {
    SUPABASE_ANON_KEY.trim()
}

fn auth_redirect_url() -> &'static str {
    AUTH_REDIRECT_URL.trim()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub email: String,
    pub user_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub signed_in: bool,
    pub email: Option<String>,
    pub user_id: Option<String>,
    pub last_synced_at: Option<i64>,
    pub last_error: Option<String>,
    pub pending: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncAuthResult {
    pub needs_confirmation: bool,
    pub status: SyncStatus,
}

fn now_ms() -> i64 {
    util::now_ms()
}

pub(crate) fn session_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SESSION_DIR).join(SESSION_FILE)
}

pub(crate) fn read_session(data_dir: &Path) -> Option<Session> {
    util::read_json::<Session>(&session_path(data_dir))
}

fn write_session(data_dir: &Path, session: &Session) -> Result<(), String> {
    let dir = data_dir.join(SESSION_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the session: {e}"))?;
    util::write_json(&session_path(data_dir), session)
        .map_err(|e| format!("Could not save the session: {e}"))
}

fn clear_session(data_dir: &Path) {
    let _ = std::fs::remove_file(session_path(data_dir));
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SyncMeta {
    #[serde(default)]
    dirty: bool,
    #[serde(default)]
    dirty_settings: bool,
    #[serde(default)]
    dirty_playlists: bool,
    #[serde(default)]
    dirty_taste: bool,
    #[serde(default)]
    last_synced_at: Option<i64>,
    #[serde(default)]
    last_error: Option<String>,
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    v2_cursor: Option<String>,
    #[serde(default)]
    last_synced_settings: Option<serde_json::Value>,
}

fn sync_meta_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SESSION_DIR).join(SYNC_META_FILE)
}

fn read_sync_meta(data_dir: &Path) -> SyncMeta {
    util::read_json::<SyncMeta>(&sync_meta_path(data_dir)).unwrap_or_default()
}

fn write_sync_meta(data_dir: &Path, meta: &SyncMeta) {
    let dir = data_dir.join(SESSION_DIR);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = util::write_json(&sync_meta_path(data_dir), meta);
}

fn ensure_device_id(data_dir: &Path) -> String {
    let _guard = sync_meta_lock();
    let mut meta = read_sync_meta(data_dir);
    if let Some(id) = meta.device_id.clone().filter(|s| !s.trim().is_empty()) {
        return id;
    }
    let id = uuid::Uuid::new_v4().to_string();
    meta.device_id = Some(id.clone());
    write_sync_meta(data_dir, &meta);
    id
}

static SYNC_META_LOCK: StdMutex<()> = StdMutex::new(());

fn sync_meta_lock() -> std::sync::MutexGuard<'static, ()> {
    SYNC_META_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn mark_sync_dirty(data_dir: &Path) {
    mark_sync_dirty_parts(data_dir, true, true, true);
}

pub fn mark_sync_dirty_parts(data_dir: &Path, settings: bool, playlists: bool, taste: bool) {
    let _guard = sync_meta_lock();
    let mut meta = read_sync_meta(data_dir);
    let changed = (settings && !meta.dirty_settings)
        || (playlists && !meta.dirty_playlists)
        || (taste && !meta.dirty_taste)
        || !meta.dirty;
    if !changed {
        return;
    }
    meta.dirty = true;
    if settings {
        meta.dirty_settings = true;
    }
    if playlists {
        meta.dirty_playlists = true;
    }
    if taste {
        meta.dirty_taste = true;
    }
    write_sync_meta(data_dir, &meta);
}

pub fn is_sync_dirty(data_dir: &Path) -> bool {
    read_sync_meta(data_dir).dirty
}

pub fn record_sync_error(data_dir: &Path, error: &str) {
    let _guard = sync_meta_lock();
    let mut meta = read_sync_meta(data_dir);
    meta.last_error = Some(error.to_string());
    write_sync_meta(data_dir, &meta);
}

pub fn clear_sync_error(data_dir: &Path) {
    let _guard = sync_meta_lock();
    let mut meta = read_sync_meta(data_dir);
    meta.last_error = None;
    write_sync_meta(data_dir, &meta);
}

pub fn set_sync_result(data_dir: &Path, error: Option<&str>) {
    set_sync_result_at(data_dir, error, None);
}

fn set_sync_result_at(data_dir: &Path, error: Option<&str>, synced_at: Option<i64>) {
    let _guard = sync_meta_lock();
    let mut meta = read_sync_meta(data_dir);
    meta.dirty = error.is_some();
    if error.is_none() {
        meta.dirty_settings = false;
        meta.dirty_playlists = false;
        meta.dirty_taste = false;
    }
    meta.last_error = error.map(str::to_string);
    if error.is_none() {
        meta.last_synced_at = synced_at.or_else(|| Some(now_ms()));
    }
    write_sync_meta(data_dir, &meta);
}

fn http() -> Result<reqwest::Client, String> {
    if !sync_enabled() {
        return Err("Vynl isn't configured.".into());
    }
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))
}

fn auth_error(status: reqwest::StatusCode, body: &str) -> String {
    let code = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error_code")
                .or_else(|| v.get("code"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    match code.as_str() {
        "invalid_credentials" => "Wrong email or password.".into(),
        "email_not_confirmed" => "Confirm your email first, then sign in.".into(),
        "user_already_exists" | "email_exists" => "That email is already registered.".into(),
        "weak_password" => "That password is too weak.".into(),
        "over_email_send_rate_limit" => {
            "Too many emails sent — wait a minute and try again.".into()
        }
        "same_password" => "Pick a different password.".into(),
        _ => {
            let msg = serde_json::from_str::<Value>(body)
                .ok()
                .and_then(|v| {
                    v.get("msg")
                        .or_else(|| v.get("message"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .filter(|m| !m.is_empty());
            if status.is_server_error() {
                format!(
                    "Vynl Sync had a problem ({}). Try again later.",
                    status.as_u16()
                )
            } else {
                msg.unwrap_or_else(|| format!("Sign-in failed ({}).", status.as_u16()))
            }
        }
    }
}

fn parse_session(value: &Value, email_hint: &str) -> Option<Session> {
    let access_token = value.get("access_token")?.as_str()?.to_string();
    let refresh_token = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let expires_in = value
        .get("expires_in")
        .and_then(Value::as_i64)
        .unwrap_or(3600);
    let user = value.get("user");
    let user_id = user
        .and_then(|u| u.get("id"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if user_id.is_empty() {
        return None;
    }
    let email = user
        .and_then(|u| u.get("email"))
        .and_then(Value::as_str)
        .unwrap_or(email_hint)
        .to_string();
    Some(Session {
        email,
        user_id,
        access_token,
        refresh_token,
        expires_at: now_ms() + expires_in.saturating_mul(1000),
    })
}

static REFRESH_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn refresh_lock() -> &'static Mutex<()> {
    REFRESH_LOCK.get_or_init(|| Mutex::new(()))
}

async fn sign_in_with_password(email: &str, password: &str) -> Result<Session, String> {
    let response = http()?
        .post(format!("{}/auth/v1/token?grant_type=password", base_url()))
        .header("apikey", anon_key())
        .header("Content-Type", "application/json")
        .json(&json!({ "email": email, "password": password }))
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(auth_error(status, &body));
    }
    let value: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    parse_session(&value, email).ok_or_else(|| "Vynl Sync returned an empty session.".into())
}

async fn sign_up_with_password(email: &str, password: &str) -> Result<Option<Session>, String> {
    let mut body = json!({ "email": email, "password": password });
    let redirect = auth_redirect_url();
    if !redirect.is_empty() {
        body["options"] = json!({ "email_redirect_to": redirect });
    }
    let response = http()?
        .post(format!("{}/auth/v1/signup", base_url()))
        .header("apikey", anon_key())
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(auth_error(status, &body));
    }
    let value: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parse_session(&value, email))
}

async fn refresh_session(data_dir: &Path, session: &Session) -> Result<Session, String> {
    if session.refresh_token.is_empty() {
        clear_session(data_dir);
        return Err("Your session expired. Sign in again.".into());
    }
    let response = http()?
        .post(format!(
            "{}/auth/v1/token?grant_type=refresh_token",
            base_url()
        ))
        .header("apikey", anon_key())
        .header("Content-Type", "application/json")
        .json(&json!({ "refresh_token": session.refresh_token }))
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        if matches!(status.as_u16(), 400 | 401 | 403) {
            clear_session(data_dir);
            return Err("Your session expired. Sign in again.".into());
        }
        return Err(format!(
            "Vynl Sync had a problem ({}). Try again later.",
            status.as_u16()
        ));
    }
    let value: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let mut fresh = parse_session(&value, &session.email)
        .ok_or_else(|| "Vynl Sync returned an empty session.".to_string())?;
    if fresh.refresh_token.is_empty() {
        fresh.refresh_token = session.refresh_token.clone();
    }
    write_session(data_dir, &fresh)?;
    Ok(fresh)
}

async fn valid_session(data_dir: &Path) -> Result<Session, String> {
    let session = read_session(data_dir).ok_or("You are not signed in.")?;
    if session.expires_at > now_ms() + 30_000 {
        return Ok(session);
    }
    let _guard = refresh_lock().lock().await;
    let session = read_session(data_dir).ok_or("You are not signed in.")?;
    if session.expires_at > now_ms() + 30_000 {
        return Ok(session);
    }
    refresh_session(data_dir, &session).await
}

pub fn status(data_dir: &Path) -> SyncStatus {
    let meta = read_sync_meta(data_dir);
    match read_session(data_dir) {
        Some(session) => SyncStatus {
            signed_in: true,
            email: Some(session.email),
            user_id: Some(session.user_id),
            last_synced_at: meta.last_synced_at,
            last_error: meta.last_error,
            pending: meta.dirty,
        },
        None => SyncStatus {
            signed_in: false,
            email: None,
            user_id: None,
            last_synced_at: None,
            last_error: None,
            pending: false,
        },
    }
}

pub async fn sign_in(
    data_dir: &Path,
    email: &str,
    password: &str,
) -> Result<SyncAuthResult, String> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') {
        return Err("Enter a valid email address.".into());
    }
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    let session = sign_in_with_password(&email, password).await?;
    write_session(data_dir, &session)?;
    Ok(SyncAuthResult {
        needs_confirmation: false,
        status: status(data_dir),
    })
}

pub async fn sign_up(
    data_dir: &Path,
    email: &str,
    password: &str,
) -> Result<SyncAuthResult, String> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') {
        return Err("Enter a valid email address.".into());
    }
    if password.len() < 6 {
        return Err("Use at least 6 characters for the password.".into());
    }
    match sign_up_with_password(&email, password).await? {
        Some(session) => {
            write_session(data_dir, &session)?;
            Ok(SyncAuthResult {
                needs_confirmation: false,
                status: status(data_dir),
            })
        }
        None => Ok(SyncAuthResult {
            needs_confirmation: true,
            status: status(data_dir),
        }),
    }
}

pub async fn confirm_email(token_hash: &str, email_type: &str) -> Result<(), String> {
    if token_hash.is_empty() {
        return Err("Missing token_hash.".into());
    }
    if email_type.is_empty() {
        return Err("Missing type.".into());
    }
    if !sync_enabled() {
        return Err("Vynl isn't configured.".into());
    }
    let response = http()?
        .post(format!("{}/auth/v1/verify", base_url()))
        .header("apikey", anon_key())
        .header("Content-Type", "application/json")
        .json(&json!({
            "type": email_type,
            "token_hash": token_hash,
        }))
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(auth_error(status, &body));
    }
    Ok(())
}

pub async fn sign_out(data_dir: &Path) -> Result<(), String> {
    if let Some(session) = read_session(data_dir)
        && sync_enabled()
        && let Ok(client) = http()
    {
        let _ = client
            .post(format!("{}/auth/v1/logout", base_url()))
            .header("apikey", anon_key())
            .header("Authorization", format!("Bearer {}", session.access_token))
            .send()
            .await;
    }
    clear_session(data_dir);
    Ok(())
}

pub(crate) async fn rest_headers(
    data_dir: &Path,
    request: reqwest::RequestBuilder,
) -> Result<reqwest::RequestBuilder, String> {
    let session = valid_session(data_dir).await?;
    Ok(request
        .header("apikey", anon_key())
        .header("Authorization", format!("Bearer {}", session.access_token)))
}

fn urlencoded_user_id(user_id: &str) -> String {
    urlencoding::encode(user_id).into_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncTrackMeta {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<i64>,
    pub duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlaylist {
    pub id: String,
    pub name: String,
    pub cover: Option<String>,
    pub paths: Vec<String>,
    pub tracks: Vec<SyncTrackMeta>,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<crate::commands::types::Settings>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub playlists: Vec<SyncPlaylist>,
    #[serde(default)]
    pub tracks: Vec<SyncTrackMeta>,
    #[serde(default)]
    pub missing: Vec<String>,
    #[serde(default)]
    pub taste: Vec<crate::services::taste::TasteEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct V2SettingsRow {
    user_id: String,
    data: serde_json::Value,
    updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct V2PlaylistRow {
    user_id: String,
    playlist_id: String,
    name: String,
    cover: Option<String>,
    position: i32,
    created_at: i64,
    updated_at: i64,
    deleted_at: Option<i64>,
    updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct V2PlaylistItemRow {
    user_id: String,
    playlist_id: String,
    item_id: String,
    position: i32,
    payload: serde_json::Value,
    updated_at: i64,
    deleted_at: Option<i64>,
    updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct V2TasteRow {
    user_id: String,
    track_key: String,
    liked: bool,
    liked_at: Option<i64>,
    plays: i32,
    last_played_at: Option<i64>,
    payload: serde_json::Value,
    updated_at: i64,
    deleted_at: Option<i64>,
    updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncedSettings {
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub accent_color: String,
    #[serde(default)]
    pub dynamic_accent: bool,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default)]
    pub eq_bands: Vec<f32>,
    #[serde(default)]
    pub display_name: String,
}

impl From<&crate::commands::types::Settings> for SyncedSettings {
    fn from(value: &crate::commands::types::Settings) -> Self {
        Self {
            theme: value.theme.clone(),
            accent_color: value.accent_color.clone(),
            dynamic_accent: value.dynamic_accent,
            eq_enabled: value.eq_enabled,
            eq_bands: value.eq_bands.clone(),
            display_name: value.display_name.clone(),
        }
    }
}

fn apply_synced_settings(data_dir: &Path, synced: &SyncedSettings) -> Result<(), String> {
    let mut current = crate::services::settings::get_settings(data_dir);
    current.theme = synced.theme.clone();
    current.accent_color = synced.accent_color.clone();
    current.dynamic_accent = synced.dynamic_accent;
    current.eq_enabled = synced.eq_enabled;
    current.eq_bands = synced.eq_bands.clone();
    current.display_name = synced.display_name.clone();
    crate::services::settings::set_settings(data_dir, current)?;
    Ok(())
}

fn sync_track_meta(
    track: &crate::commands::types::LibraryTrack,
    source_url: Option<String>,
) -> SyncTrackMeta {
    SyncTrackMeta {
        id: track.id.clone(),
        path: track.path.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        year: track.year,
        duration: (track.duration > 0.0).then_some(track.duration),
        cover: track.cover.clone(),
        source_url,
        added_at: track.added_at,
    }
}

fn stream_from_meta(meta: &SyncTrackMeta) -> CatalogueTrack {
    CatalogueTrack {
        id: meta.id.clone(),
        title: meta.title.clone(),
        artist: meta.artist.clone(),
        artists: vec![CatalogueArtistRef {
            name: meta.artist.clone(),
            id: None,
        }],
        album: if meta.album.is_empty() {
            None
        } else {
            Some(CatalogueAlbumRef {
                name: meta.album.clone(),
                id: None,
            })
        },
        duration: meta.duration.filter(|d| *d > 0.0),
        cover: meta.cover.clone(),
        explicit: false,
    }
}

fn sync_state_cache_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("sync_state.json")
}

fn write_sync_state_cache_rs(data_dir: &Path, state: &SyncState) {
    let _ = util::write_json(&sync_state_cache_path(data_dir), state);
}

pub fn read_sync_state_cache(data_dir: &Path) -> Option<SyncState> {
    let path = sync_state_cache_path(data_dir);
    let data = std::fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

fn deleted_playlists_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("sync_deleted.json")
}

fn read_deleted_playlists(data_dir: &Path) -> std::collections::HashMap<String, i64> {
    let path = deleted_playlists_path(data_dir);
    std::fs::read(&path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

fn write_deleted_playlists(data_dir: &Path, map: &std::collections::HashMap<String, i64>) {
    let _ = util::write_json(&deleted_playlists_path(data_dir), map);
}

static DELETED_LOCK: StdMutex<()> = StdMutex::new(());

fn deleted_lock() -> std::sync::MutexGuard<'static, ()> {
    DELETED_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn record_deleted_playlist(data_dir: &Path, id: &str) {
    let _guard = deleted_lock();
    let mut map = read_deleted_playlists(data_dir);
    map.insert(id.to_string(), util::now_ms());
    write_deleted_playlists(data_dir, &map);
}

fn forget_deleted_playlist(data_dir: &Path, id: &str) {
    let _guard = deleted_lock();
    let mut map = read_deleted_playlists(data_dir);
    if map.remove(id).is_some() {
        write_deleted_playlists(data_dir, &map);
    }
}

pub fn build_sync_state(
    data_dir: &Path,
    output_dir: &Path,
    settings: &crate::commands::types::Settings,
) -> SyncState {
    let tracks = crate::services::library::load_cache(data_dir).unwrap_or_default();

    let mut url_by_file: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for entry in crate::services::history::ok_entries(data_dir) {
        url_by_file.entry(entry.file).or_insert(entry.url);
    }

    let track_meta: Vec<SyncTrackMeta> = tracks
        .iter()
        .filter(|t| t.path.starts_with("ytm:"))
        .map(|t| sync_track_meta(t, url_by_file.get(&t.path).cloned()))
        .collect();
    let by_path: std::collections::HashMap<&str, &SyncTrackMeta> =
        track_meta.iter().map(|t| (t.path.as_str(), t)).collect();

    let missing = std::collections::BTreeSet::new();
    let mut playlists_out = Vec::new();
    for meta in playlists::list_playlists(output_dir) {
        let Some(full) = playlists::get_playlist(output_dir, &meta.id) else {
            continue;
        };
        let mut playlist_tracks = full
            .paths
            .iter()
            .filter_map(|p| by_path.get(p.as_str()).map(|t| (*t).clone()))
            .collect::<Vec<_>>();
        let mut seen_tracks: std::collections::HashSet<String> =
            playlist_tracks.iter().map(|t| t.path.clone()).collect();
        for stream in &full.streams {
            let id = stream.id.trim();
            if id.is_empty() {
                continue;
            }
            let path = format!("ytm:{id}");
            if !seen_tracks.insert(path.clone()) {
                continue;
            }
            let source_url = url_by_file.get(&path).cloned();
            playlist_tracks.push(SyncTrackMeta {
                id: id.to_string(),
                path,
                title: stream.title.clone(),
                artist: stream.artist.clone(),
                album: stream
                    .album
                    .as_ref()
                    .map(|album| album.name.clone())
                    .unwrap_or_default(),
                year: None,
                duration: stream.duration.filter(|d| *d > 0.0),
                cover: stream.cover.clone(),
                source_url,
                added_at: None,
            });
        }
        let portable_paths: Vec<String> = full
            .paths
            .iter()
            .filter(|p| p.starts_with("ytm:"))
            .cloned()
            .collect();
        playlists_out.push(SyncPlaylist {
            id: meta.id.clone(),
            name: meta.name.clone(),
            cover: full.cover.clone(),
            paths: portable_paths,
            tracks: playlist_tracks,
            created_at: meta.created_at,
            updated_at: meta.updated_at,
            deleted_at: None,
        });
    }

    let active_ids: std::collections::HashSet<String> =
        playlists_out.iter().map(|p| p.id.clone()).collect();
    for (id, deleted_at) in read_deleted_playlists(data_dir) {
        if active_ids.contains(&id) {
            continue;
        }
        playlists_out.push(SyncPlaylist {
            id,
            name: String::new(),
            cover: None,
            paths: Vec::new(),
            tracks: Vec::new(),
            created_at: 0,
            updated_at: deleted_at,
            deleted_at: Some(deleted_at),
        });
    }

    SyncState {
        version: 1,
        settings: Some(settings.clone()),
        order: playlists::read_order(output_dir),
        playlists: playlists_out,
        tracks: track_meta,
        missing: missing.into_iter().collect(),
        taste: crate::services::taste::load(data_dir),
    }
}

fn ms_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn is_portable_path(path: &str) -> bool {
    path.starts_with("ytm:")
}

fn portable_track_key(path: &str) -> Option<String> {
    if is_portable_path(path) {
        Some(path.to_string())
    } else {
        None
    }
}

fn v2_settings_data(settings: &crate::commands::types::Settings) -> serde_json::Value {
    let synced = SyncedSettings::from(settings);
    serde_json::to_value(synced).unwrap_or(serde_json::json!({}))
}

async fn v2_upsert<T: serde::Serialize>(
    data_dir: &Path,
    table: &str,
    conflict: &str,
    rows: &[T],
) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    let request = http()?
        .post(format!(
            "{}/rest/v1/{table}?on_conflict={conflict}",
            base_url()
        ))
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&rows);
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "Sync v2 upsert {table} failed (HTTP {status}): {body}"
        ));
    }
    Ok(())
}

async fn v2_fetch<T: serde::de::DeserializeOwned>(
    data_dir: &Path,
    table: &str,
    select: &str,
    since: Option<i64>,
) -> Result<Vec<T>, String> {
    let session = valid_session(data_dir).await?;
    let uid = urlencoded_user_id(&session.user_id);
    let mut url = format!(
        "{}/rest/v1/{table}?select={select}&user_id=eq.{uid}",
        base_url()
    );
    if let Some(since) = since {
        url.push_str(&format!("&updated_at=gt.{since}"));
    }
    let request = http()?.get(url).header("Accept", "application/json");
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Sync v2 fetch {table} failed (HTTP {status}): {body}"
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Could not read sync v2 {table}: {e}"))
}

async fn v2_rpc_push(
    data_dir: &Path,
    settings: Option<serde_json::Value>,
    playlists: Vec<serde_json::Value>,
    items: Vec<serde_json::Value>,
    taste: Vec<serde_json::Value>,
) -> Result<(), String> {
    let request = http()?
        .post(format!("{}/rest/v1/rpc/sync_v2_push", base_url()))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "p_settings": settings,
            "p_playlists": playlists,
            "p_items": items,
            "p_taste": taste,
        }));
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Sync v2 RPC failed (HTTP {status}): {body}"));
    }
    Ok(())
}

fn v2_is_missing_rpc(err: &str) -> bool {
    let l = err.to_lowercase();
    v2_is_missing_table(err)
        || l.contains("42883")
        || l.contains("function") && l.contains("does not exist")
        || l.contains("pgrst202")
}
fn v2_is_missing_table(err: &str) -> bool {
    let l = err.to_lowercase();
    l.contains("42p01")
        || (l.contains("relation") && l.contains("does not exist"))
        || l.contains("404")
}

async fn push_sync_v2(
    data_dir: &Path,
    output_dir: &Path,
    settings: &crate::commands::types::Settings,
) -> Result<(), String> {
    let session = valid_session(data_dir).await?;
    let device_id = ensure_device_id(data_dir);
    let now = now_ms();
    let meta = read_sync_meta(data_dir);
    let never_synced = meta.last_synced_at.is_none();
    let any_granular = meta.dirty_settings || meta.dirty_playlists || meta.dirty_taste;
    let push_settings = never_synced || meta.dirty_settings || (meta.dirty && !any_granular);
    let push_playlists = never_synced || meta.dirty_playlists || (meta.dirty && !any_granular);
    let push_taste_flag = never_synced || meta.dirty_taste || (meta.dirty && !any_granular);
    if !never_synced && !meta.dirty && !any_granular {
        return Ok(());
    }

    let settings_payload = if push_settings {
        Some(
            serde_json::json!({ "data": v2_settings_data(settings), "updated_at": now, "updated_by": device_id }),
        )
    } else {
        None
    };

    let mut playlist_rows: Vec<V2PlaylistRow> = Vec::new();
    let mut item_rows: Vec<V2PlaylistItemRow> = Vec::new();
    let mut active_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    if push_playlists {
        let deleted = read_deleted_playlists(data_dir);
        let local_playlists = playlists::list_playlists(output_dir);
        for (pos, meta) in local_playlists.iter().enumerate() {
            let Some(full) = playlists::get_playlist(output_dir, &meta.id) else {
                continue;
            };
            active_ids.insert(meta.id.clone());
            playlist_rows.push(V2PlaylistRow {
                user_id: session.user_id.clone(),
                playlist_id: meta.id.clone(),
                name: meta.name.clone(),
                cover: full.cover.clone(),
                position: pos as i32,
                created_at: meta.created_at,
                updated_at: meta.updated_at,
                deleted_at: None,
                updated_by: device_id.clone(),
            });
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut item_pos = 0i32;
            for stream in &full.streams {
                let id = stream.id.trim();
                if id.is_empty() {
                    continue;
                }
                let key = format!("ytm:{id}");
                if !seen.insert(key.clone()) {
                    continue;
                }
                let payload = serde_json::json!({
                    "id": id, "title": stream.title, "artist": stream.artist,
                    "album": stream.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                    "duration": stream.duration, "cover": stream.cover,
                    "sourceUrl": format!("https://music.youtube.com/watch?v={id}")
                });
                item_rows.push(V2PlaylistItemRow {
                    user_id: session.user_id.clone(),
                    playlist_id: meta.id.clone(),
                    item_id: key,
                    position: item_pos,
                    payload,
                    updated_at: meta.updated_at,
                    deleted_at: None,
                    updated_by: device_id.clone(),
                });
                item_pos += 1;
            }
            for pth in &full.paths {
                if !is_portable_path(pth) {
                    continue;
                }
                if !seen.insert(pth.clone()) {
                    continue;
                }
                let id = pth.trim_start_matches("ytm:").to_string();
                let payload = serde_json::json!({"id": id, "title": id, "artist": "", "album": "", "duration": null, "cover": null, "sourceUrl": format!("https://music.youtube.com/watch?v={id}")});
                item_rows.push(V2PlaylistItemRow {
                    user_id: session.user_id.clone(),
                    playlist_id: meta.id.clone(),
                    item_id: pth.clone(),
                    position: item_pos,
                    payload,
                    updated_at: meta.updated_at,
                    deleted_at: None,
                    updated_by: device_id.clone(),
                });
                item_pos += 1;
            }
        }
        for (id, deleted_at) in deleted {
            if active_ids.contains(&id) {
                continue;
            }
            playlist_rows.push(V2PlaylistRow {
                user_id: session.user_id.clone(),
                playlist_id: id,
                name: String::new(),
                cover: None,
                position: 0,
                created_at: deleted_at,
                updated_at: deleted_at,
                deleted_at: Some(deleted_at),
                updated_by: device_id.clone(),
            });
        }
        // Tombstone remote items removed locally (snapshot; pull-before-push in command reduces races).
        if !active_ids.is_empty() {
            let remote_items: Vec<V2PlaylistItemRowOut> = v2_fetch(
                data_dir,
                "sync_playlist_items",
                "playlist_id,item_id,deleted_at",
                None,
            )
            .await
            .unwrap_or_default();
            let local_keys: std::collections::HashSet<(String, String)> = item_rows
                .iter()
                .map(|r| (r.playlist_id.clone(), r.item_id.clone()))
                .collect();
            for r in remote_items {
                if r.deleted_at.is_some() || !active_ids.contains(&r.playlist_id) {
                    continue;
                }
                if local_keys.contains(&(r.playlist_id.clone(), r.item_id.clone())) {
                    continue;
                }
                item_rows.push(V2PlaylistItemRow {
                    user_id: session.user_id.clone(),
                    playlist_id: r.playlist_id,
                    item_id: r.item_id,
                    position: 0,
                    payload: serde_json::json!({}),
                    updated_at: now,
                    deleted_at: Some(now),
                    updated_by: device_id.clone(),
                });
            }
        }
    }

    let mut taste_rows: Vec<V2TasteRow> = Vec::new();
    if push_taste_flag {
        let last_synced = read_sync_meta(data_dir).last_synced_at.unwrap_or(0);
        let taste = crate::services::taste::load(data_dir);
        taste_rows = taste
            .into_iter()
            .filter_map(|e| {
                let key = portable_track_key(&format!("ytm:{}", e.track.id))
                    .or_else(|| portable_track_key(&e.track.id))?;
                let changed = last_synced == 0
                    || (e.last_played as i64) > last_synced
                    || e.liked_at.map(ms_i64).unwrap_or(0) > last_synced;
                if !changed {
                    return None;
                }
                let payload = serde_json::to_value(&e.track).unwrap_or(serde_json::json!({}));
                Some(V2TasteRow {
                    user_id: session.user_id.clone(),
                    track_key: key,
                    liked: e.liked,
                    liked_at: e.liked_at.map(ms_i64),
                    plays: e.plays as i32,
                    last_played_at: (e.last_played > 0).then(|| ms_i64(e.last_played)),
                    payload,
                    updated_at: now,
                    deleted_at: None,
                    updated_by: device_id.clone(),
                })
            })
            .collect();
    }

    // Try atomic RPC; fall back to individual REST upserts.
    let p_json: Vec<serde_json::Value> = if push_playlists {
        playlist_rows
            .iter()
            .filter_map(|r| serde_json::to_value(r).ok())
            .collect()
    } else {
        vec![]
    };
    let i_json: Vec<serde_json::Value> = if push_playlists {
        item_rows
            .iter()
            .filter_map(|r| serde_json::to_value(r).ok())
            .collect()
    } else {
        vec![]
    };
    let t_json: Vec<serde_json::Value> = if push_taste_flag {
        taste_rows
            .iter()
            .filter_map(|r| serde_json::to_value(r).ok())
            .collect()
    } else {
        vec![]
    };
    let rpc_res = v2_rpc_push(data_dir, settings_payload.clone(), p_json, i_json, t_json).await;
    if let Err(e) = rpc_res {
        if !v2_is_missing_rpc(&e) {
            return Err(e);
        }
        if let Some(s) = settings_payload {
            let row = V2SettingsRow {
                user_id: session.user_id.clone(),
                data: s["data"].clone(),
                updated_by: device_id.clone(),
            };
            v2_upsert(data_dir, "sync_settings", "user_id", &[row]).await?;
        }
        if push_playlists {
            v2_upsert(
                data_dir,
                "sync_playlists",
                "user_id,playlist_id",
                &playlist_rows,
            )
            .await?;
            v2_upsert(
                data_dir,
                "sync_playlist_items",
                "user_id,playlist_id,item_id",
                &item_rows,
            )
            .await?;
        }
        if push_taste_flag {
            v2_upsert(data_dir, "sync_taste", "user_id,track_key", &taste_rows).await?;
        }
    }

    let mut m = read_sync_meta(data_dir);
    m.last_synced_settings = Some(v2_settings_data(settings));
    write_sync_meta(data_dir, &m);
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
struct V2SettingsRowOut {
    #[serde(default)]
    data: serde_json::Value,
    #[serde(default)]
    updated_at: i64,
}
#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
struct V2PlaylistRowOut {
    #[serde(default)]
    playlist_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    cover: Option<String>,
    #[serde(default)]
    position: i32,
    #[serde(default)]
    created_at: i64,
    #[serde(default)]
    updated_at: i64,
    #[serde(default)]
    deleted_at: Option<i64>,
}
#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
struct V2PlaylistItemRowOut {
    #[serde(default)]
    playlist_id: String,
    #[serde(default)]
    item_id: String,
    #[serde(default)]
    position: i32,
    #[serde(default)]
    payload: serde_json::Value,
    #[serde(default)]
    deleted_at: Option<i64>,
    #[serde(default)]
    updated_at: i64,
}
#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
struct V2TasteRowOut {
    #[serde(default)]
    #[allow(dead_code)]
    track_key: String,
    #[serde(default)]
    liked: bool,
    #[serde(default)]
    liked_at: Option<i64>,
    #[serde(default)]
    plays: i32,
    #[serde(default)]
    last_played_at: Option<i64>,
    #[serde(default)]
    payload: serde_json::Value,
    #[serde(default)]
    deleted_at: Option<i64>,
    #[serde(default)]
    updated_at: i64,
}

async fn pull_sync_v2(data_dir: &Path, output_dir: &Path) -> Result<SyncState, String> {
    let meta = read_sync_meta(data_dir);
    let cursor = meta
        .v2_cursor
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok());
    let since = if meta.dirty { None } else { cursor };

    // Delta probe
    let mut delta_settings = false;
    let mut delta_playlists = false;
    let mut delta_items = false;
    let mut delta_taste = false;
    if let Some(since) = since {
        let s: Vec<V2SettingsRowOut> =
            v2_fetch(data_dir, "sync_settings", "updated_at", Some(since)).await?;
        let p: Vec<V2PlaylistRowOut> =
            v2_fetch(data_dir, "sync_playlists", "updated_at", Some(since)).await?;
        let i: Vec<V2PlaylistItemRowOut> =
            v2_fetch(data_dir, "sync_playlist_items", "updated_at", Some(since)).await?;
        let t: Vec<V2TasteRowOut> =
            v2_fetch(data_dir, "sync_taste", "updated_at", Some(since)).await?;
        delta_settings = !s.is_empty();
        delta_playlists = !p.is_empty();
        delta_items = !i.is_empty();
        delta_taste = !t.is_empty();
        if !delta_settings && !delta_playlists && !delta_items && !delta_taste {
            return Ok(read_sync_state_cache(data_dir).unwrap_or_else(|| {
                build_sync_state(
                    data_dir,
                    output_dir,
                    &crate::services::settings::get_settings(data_dir),
                )
            }));
        }
    }

    let has_cache = read_sync_state_cache(data_dir).is_some();
    let full = since.is_none() || !has_cache;

    // Fetch: full when no cursor/cache; otherwise only changed tables.
    let settings_rows: Vec<V2SettingsRowOut> = if full || delta_settings {
        v2_fetch(data_dir, "sync_settings", "data,updated_at", None).await?
    } else {
        Vec::new()
    };
    let playlist_rows: Vec<V2PlaylistRowOut> = if full || delta_playlists || delta_items {
        v2_fetch(
            data_dir,
            "sync_playlists",
            "playlist_id,name,cover,position,created_at,updated_at,deleted_at",
            None,
        )
        .await?
    } else {
        Vec::new()
    };
    let item_rows: Vec<V2PlaylistItemRowOut> = if full || delta_items || delta_playlists {
        v2_fetch(
            data_dir,
            "sync_playlist_items",
            "playlist_id,item_id,position,payload,deleted_at,updated_at",
            None,
        )
        .await?
    } else {
        Vec::new()
    };
    let taste_rows: Vec<V2TasteRowOut> = if full || delta_taste {
        v2_fetch(
            data_dir,
            "sync_taste",
            "track_key,liked,liked_at,plays,last_played_at,payload,deleted_at,updated_at",
            None,
        )
        .await?
    } else {
        Vec::new()
    };

    if settings_rows.is_empty()
        && playlist_rows.is_empty()
        && item_rows.is_empty()
        && taste_rows.is_empty()
    {
        return Err(format!("{NO_REMOTE_STATE}."));
    }

    let mut by_playlist: std::collections::HashMap<String, Vec<&V2PlaylistItemRowOut>> =
        std::collections::HashMap::new();
    for row in &item_rows {
        if row.deleted_at.is_some() {
            continue;
        }
        by_playlist
            .entry(row.playlist_id.clone())
            .or_default()
            .push(row);
    }
    for items in by_playlist.values_mut() {
        items.sort_by_key(|r| r.position);
    }

    let mut playlists_out: Vec<SyncPlaylist> = Vec::new();
    let mut order: Vec<(i32, String)> = Vec::new();
    for p in &playlist_rows {
        let updated = p.updated_at;
        let created = p.created_at;
        let deleted = p.deleted_at;
        if deleted.is_some() {
            playlists_out.push(SyncPlaylist {
                id: p.playlist_id.clone(),
                name: String::new(),
                cover: None,
                paths: vec![],
                tracks: vec![],
                created_at: created,
                updated_at: updated,
                deleted_at: deleted,
            });
            continue;
        }
        let mut tracks = Vec::new();
        let mut paths = Vec::new();
        for item in by_playlist.get(&p.playlist_id).into_iter().flatten() {
            let id = item
                .payload
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| item.item_id.trim_start_matches("ytm:"));
            let key = portable_track_key(&item.item_id).unwrap_or_else(|| format!("ytm:{id}"));
            let meta = SyncTrackMeta {
                id: id.to_string(),
                path: key.clone(),
                title: item
                    .payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or(id)
                    .to_string(),
                artist: item
                    .payload
                    .get("artist")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                album: item
                    .payload
                    .get("album")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                year: None,
                duration: item.payload.get("duration").and_then(|v| v.as_f64()),
                cover: item
                    .payload
                    .get("cover")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                source_url: item
                    .payload
                    .get("sourceUrl")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                added_at: None,
            };
            paths.push(key);
            tracks.push(meta);
        }
        playlists_out.push(SyncPlaylist {
            id: p.playlist_id.clone(),
            name: p.name.clone(),
            cover: p.cover.clone(),
            paths,
            tracks,
            created_at: created,
            updated_at: updated,
            deleted_at: None,
        });
        order.push((p.position, p.playlist_id.clone()));
    }
    order.sort_by_key(|(p, _)| *p);
    let order: Vec<String> = order.into_iter().map(|(_, id)| id).collect();

    // Per-field merge: keep local field if changed since last synced snapshot, else take remote.
    let full_settings = settings_rows
        .first()
        .and_then(|r| serde_json::from_value::<SyncedSettings>(r.data.clone()).ok())
        .map(|s| {
            let mut cur = crate::services::settings::get_settings(data_dir);
            let last = meta.last_synced_settings.clone().unwrap_or_default();
            let local = v2_settings_data(&cur);
            let remote = serde_json::to_value(&s).unwrap_or_default();
            let pick = |field: &str| -> serde_json::Value {
                let l = local.get(field).cloned().unwrap_or(serde_json::Value::Null);
                let ls = last.get(field).cloned().unwrap_or(serde_json::Value::Null);
                let r = remote
                    .get(field)
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                if l != ls { l } else { r }
            };
            if let Some(v) = pick("theme").as_str() {
                cur.theme = v.to_string();
            }
            if let Some(v) = pick("accentColor").as_str() {
                cur.accent_color = v.to_string();
            }
            if let Some(v) = pick("dynamicAccent").as_bool() {
                cur.dynamic_accent = v;
            }
            if let Some(v) = pick("eqEnabled").as_bool() {
                cur.eq_enabled = v;
            }
            if let Some(v) = pick("eqBands").as_array() {
                cur.eq_bands = v
                    .iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                    .collect::<Vec<f32>>();
            }
            if let Some(v) = pick("displayName").as_str() {
                cur.display_name = v.to_string();
            }
            cur
        });

    let max_remote_all = settings_rows
        .iter()
        .map(|r| r.updated_at)
        .max()
        .unwrap_or(0)
        .max(
            playlist_rows
                .iter()
                .map(|p| p.updated_at)
                .max()
                .unwrap_or(0),
        )
        .max(item_rows.iter().map(|i| i.updated_at).max().unwrap_or(0))
        .max(taste_rows.iter().map(|t| t.updated_at).max().unwrap_or(0));

    let taste = taste_rows
        .into_iter()
        .filter(|r| r.deleted_at.is_none())
        .filter_map(|r| {
            let track: CatalogueTrack = serde_json::from_value(r.payload).ok()?;
            Some(crate::services::taste::TasteEntry {
                track,
                plays: r.plays.max(0) as u32,
                last_played: r.last_played_at.unwrap_or(0).max(0) as u64,
                liked: r.liked,
                liked_at: r.liked_at.map(|v| v.max(0) as u64),
            })
        })
        .collect();

    let state = SyncState {
        version: 2,
        settings: full_settings,
        order,
        playlists: playlists_out,
        tracks: vec![],
        missing: vec![],
        taste,
    };
    validate_sync_state(&state)?;
    let report = apply_sync_state(data_dir, output_dir, &state);
    write_sync_state_cache_rs(data_dir, &state);
    let max_remote = if max_remote_all > 0 {
        Some(max_remote_all)
    } else {
        None
    };
    if report.errors.is_empty() {
        set_sync_result_at(data_dir, None, max_remote);
        let mut m = read_sync_meta(data_dir);
        if max_remote_all > 0 {
            m.v2_cursor = Some(max_remote_all.to_string());
        }
        m.last_synced_settings = Some(v2_settings_data(&crate::services::settings::get_settings(
            data_dir,
        )));
        write_sync_meta(data_dir, &m);
    } else {
        let joined = report.errors.join("; ");
        set_sync_result_at(data_dir, Some(&joined), max_remote);
    }
    Ok(state)
}
pub async fn push_sync_state(
    data_dir: &Path,
    output_dir: &Path,
    settings: &crate::commands::types::Settings,
) -> Result<(), String> {
    let result = match push_sync_v2(data_dir, output_dir, settings).await {
        Ok(()) => Ok(()),
        Err(e) if v2_is_missing_table(&e) => {
            push_sync_state_inner(data_dir, output_dir, settings).await
        }
        Err(e) => Err(e),
    };
    match &result {
        Ok(()) => set_sync_result(data_dir, None),
        Err(error) => set_sync_result(data_dir, Some(error)),
    }
    result
}

async fn fetch_remote_updated_at(data_dir: &Path) -> Result<Option<i64>, String> {
    let session = valid_session(data_dir).await?;
    let uid = urlencoded_user_id(&session.user_id);
    let request = http()?
        .get(format!(
            "{}/rest/v1/sync_state?select=updated_at&user_id=eq.{uid}",
            base_url()
        ))
        .header("Accept", "application/json");
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        if status.as_u16() == 404 {
            return Ok(None);
        }
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Sync push failed (HTTP {status}): {body}"));
    }
    let body = response.text().await.unwrap_or_default();
    let list: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap_or_default();
    let updated = list
        .first()
        .and_then(|row| row.get("updated_at"))
        .and_then(|v| v.as_i64());
    Ok(updated)
}

async fn push_sync_state_inner(
    data_dir: &Path,
    output_dir: &Path,
    settings: &crate::commands::types::Settings,
) -> Result<(), String> {
    let session = valid_session(data_dir).await?;
    let meta = read_sync_meta(data_dir);
    let last_synced = meta.last_synced_at.unwrap_or(0);

    if let Ok(Some(remote_updated)) = fetch_remote_updated_at(data_dir).await
        && remote_updated > last_synced
    {
        return Err("Conflict: remote has newer changes. Pull first.".to_string());
    }

    let state = build_sync_state(data_dir, output_dir, settings);
    write_sync_state_cache_rs(data_dir, &state);
    let data =
        serde_json::to_value(&state).map_err(|e| format!("Could not encode sync state: {e}"))?;
    let request = http()?
        .post(format!(
            "{}/rest/v1/sync_state?on_conflict=user_id",
            base_url()
        ))
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&[serde_json::json!({
            "user_id": session.user_id,
            "data": data,
            "updated_at": util::now_ms(),
        })]);
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Sync push failed (HTTP {status}): {body}"));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaylistAction {
    Create,
    Update,
    Keep,
    Delete,
}

fn playlist_action(local: Option<&Playlist>, remote: &SyncPlaylist) -> PlaylistAction {
    match local {
        None => {
            if remote.deleted_at.is_some() {
                PlaylistAction::Keep
            } else {
                PlaylistAction::Create
            }
        }
        Some(local) => match remote.deleted_at {
            Some(deleted_at) if local.updated_at <= deleted_at => PlaylistAction::Delete,
            Some(_) => PlaylistAction::Keep,
            None if remote.updated_at > local.updated_at => PlaylistAction::Update,
            None => PlaylistAction::Keep,
        },
    }
}

fn validate_sync_state(state: &SyncState) -> Result<(), String> {
    if state.version == 0 || state.version > SUPPORTED_SYNC_VERSION {
        return Err(format!(
            "Unsupported cloud sync state version ({}).",
            state.version
        ));
    }
    let mut ids = std::collections::HashSet::new();
    for playlist in &state.playlists {
        if playlist.id.trim().is_empty() {
            return Err("Cloud sync state contains a playlist without an id.".into());
        }
        if !ids.insert(playlist.id.clone()) {
            return Err("Cloud sync state contains duplicate playlist ids.".into());
        }
    }
    Ok(())
}

fn remote_streams(
    remote: &SyncPlaylist,
    meta_by_path: &std::collections::HashMap<&str, &SyncTrackMeta>,
) -> Vec<CatalogueTrack> {
    let mut metas: std::collections::HashMap<String, &SyncTrackMeta> =
        std::collections::HashMap::new();
    for meta in &remote.tracks {
        if meta.path.starts_with("ytm:") && !meta.id.is_empty() {
            metas.entry(meta.id.clone()).or_insert(meta);
        }
    }
    for path in &remote.paths {
        if let Some(meta) = meta_by_path.get(path.as_str())
            && meta.path.starts_with("ytm:")
            && !meta.id.is_empty()
        {
            metas.entry(meta.id.clone()).or_insert(meta);
        }
    }
    metas.into_values().map(stream_from_meta).collect()
}

#[derive(Debug, Default)]
struct ApplyReport {
    created: usize,
    updated: usize,
    deleted: usize,
    errors: Vec<String>,
}

fn apply_sync_state(data_dir: &Path, output_dir: &Path, state: &SyncState) -> ApplyReport {
    let mut report = ApplyReport::default();
    let local_metas = playlists::list_playlists(output_dir);
    let mut local_ids: std::collections::HashSet<String> =
        local_metas.iter().map(|meta| meta.id.clone()).collect();
    let mut local_names: std::collections::HashSet<String> = local_metas
        .iter()
        .map(|meta| meta.name.trim().to_lowercase())
        .collect();
    let meta_by_path: std::collections::HashMap<&str, &SyncTrackMeta> = state
        .tracks
        .iter()
        .map(|track| (track.path.as_str(), track))
        .collect();

    for remote in &state.playlists {
        let local = if local_ids.contains(&remote.id) {
            playlists::get_playlist(output_dir, &remote.id)
        } else {
            let name_key = remote.name.trim().to_lowercase();
            local_metas
                .iter()
                .find(|meta| meta.name.trim().to_lowercase() == name_key)
                .and_then(|meta| playlists::get_playlist(output_dir, &meta.id))
        };
        match playlist_action(local.as_ref(), remote) {
            PlaylistAction::Delete => {
                match playlists::delete_playlist(output_dir, data_dir, &remote.id) {
                    Ok(_) => {
                        report.deleted += 1;
                        local_ids.remove(&remote.id);
                        if let Some(local) = &local {
                            local_names.remove(&local.name.trim().to_lowercase());
                        }
                    }
                    Err(error) => report.errors.push(format!("delete {}: {error}", remote.id)),
                }
            }
            PlaylistAction::Keep => {
                if let Some(local) = &local {
                    if remote.deleted_at.is_some()
                        && local.updated_at > remote.deleted_at.unwrap_or(0)
                    {
                        forget_deleted_playlist(data_dir, &local.id);
                    }
                    let streams = remote_streams(remote, &meta_by_path);
                    if !streams.is_empty()
                        && let Err(error) =
                            playlists::add_streams_to_playlist(output_dir, &local.id, &streams)
                    {
                        report
                            .errors
                            .push(format!("restore details for {}: {error}", local.id));
                    }
                }
            }
            PlaylistAction::Update => {
                let Some(local) = local else { continue };
                let mut merged = local.clone();
                let streams = remote_streams(remote, &meta_by_path);
                if !streams.is_empty() {
                    merged.streams = streams;
                }
                let mut paths = remote
                    .paths
                    .iter()
                    .filter(|p| p.starts_with("ytm:"))
                    .cloned()
                    .collect::<Vec<_>>();
                let mut seen: std::collections::HashSet<String> = paths.iter().cloned().collect();
                for p in &local.paths {
                    if !p.starts_with("ytm:") && seen.insert(p.clone()) {
                        paths.push(p.clone());
                    }
                }
                merged.name = remote.name.clone();
                merged.paths = paths;
                merged.cover = remote.cover.clone();
                merged.created_at = remote.created_at;
                merged.updated_at = remote.updated_at;
                match playlists::upsert_playlist(output_dir, &merged) {
                    Ok(_) => {
                        report.updated += 1;
                        local_names.remove(&local.name.trim().to_lowercase());
                        local_names.insert(remote.name.trim().to_lowercase());
                    }
                    Err(error) => report.errors.push(format!("update {}: {error}", remote.id)),
                }
            }
            PlaylistAction::Create => {
                let synced = Playlist {
                    id: remote.id.clone(),
                    name: remote.name.clone(),
                    paths: remote.paths.clone(),
                    streams: remote_streams(remote, &meta_by_path),
                    adds: Vec::new(),
                    removals: Vec::new(),
                    cover: remote.cover.clone(),
                    created_at: remote.created_at,
                    updated_at: remote.updated_at,
                };
                match playlists::upsert_playlist(output_dir, &synced) {
                    Ok(_) => {
                        report.created += 1;
                        local_ids.insert(remote.id.clone());
                        local_names.insert(remote.name.trim().to_lowercase());
                    }
                    Err(error) => report.errors.push(format!("create {}: {error}", remote.id)),
                }
            }
        }
    }

    if !state.order.is_empty()
        && let Err(error) = playlists::reorder_playlists(output_dir, &state.order)
    {
        report.errors.push(format!("order: {error}"));
    }
    if let Some(settings) = &state.settings
        && let Err(error) = apply_synced_settings(data_dir, &SyncedSettings::from(settings))
    {
        report.errors.push(format!("settings: {error}"));
    }
    if !state.taste.is_empty() {
        let mut merged: std::collections::HashMap<String, crate::services::taste::TasteEntry> =
            std::collections::HashMap::new();
        for entry in crate::services::taste::load(data_dir)
            .into_iter()
            .chain(state.taste.clone())
        {
            let id = entry.track.id.clone();
            match merged.get_mut(&id) {
                Some(existing) => {
                    existing.plays = existing.plays.max(entry.plays);
                    if entry.last_played > existing.last_played {
                        existing.last_played = entry.last_played;
                        existing.track = entry.track.clone();
                    }
                    if entry.liked {
                        existing.liked = true;
                        existing.liked_at = match (existing.liked_at, entry.liked_at) {
                            (Some(a), Some(b)) => Some(a.max(b)),
                            (Some(a), None) => Some(a),
                            (None, Some(b)) => Some(b),
                            (None, None) => None,
                        };
                    }
                }
                None => {
                    merged.insert(id, entry);
                }
            }
        }
        if let Err(error) =
            crate::services::taste::save(data_dir, &merged.into_values().collect::<Vec<_>>())
        {
            report.errors.push(format!("taste: {error}"));
        }
    }
    report
}

async fn pull_sync_state_v1(data_dir: &Path, output_dir: &Path) -> Result<SyncState, String> {
    let session = valid_session(data_dir).await?;
    let uid = urlencoded_user_id(&session.user_id);
    let request = http()?
        .get(format!(
            "{}/rest/v1/sync_state?select=data,updated_at&user_id=eq.{uid}",
            base_url()
        ))
        .header("Accept", "application/json");
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Sync pull failed (HTTP {status}): {body}"));
    }
    let body = response.text().await.unwrap_or_default();
    let list: Vec<serde_json::Value> =
        serde_json::from_str(&body).map_err(|e| format!("Could not read the sync state: {e}"))?;
    let row = list
        .into_iter()
        .next()
        .ok_or_else(|| format!("{NO_REMOTE_STATE}."))?;
    let remote_updated = row.get("updated_at").and_then(|value| value.as_i64());
    let data = row
        .get("data")
        .cloned()
        .ok_or_else(|| "Cloud sync state is empty.".to_string())?;
    let state: SyncState = serde_json::from_value(data)
        .map_err(|e| format!("That cloud sync state isn't readable: {e}"))?;

    validate_sync_state(&state)?;
    let report = apply_sync_state(data_dir, output_dir, &state);
    write_sync_state_cache_rs(data_dir, &state);
    if report.errors.is_empty() {
        set_sync_result_at(data_dir, None, remote_updated);
    } else {
        for error in &report.errors {
            log::error!("[Vynl sync] {error}");
        }
        let joined = report.errors.join("; ");
        set_sync_result_at(data_dir, Some(&joined), remote_updated);
    }

    Ok(state)
}

pub async fn pull_sync_state(data_dir: &Path, output_dir: &Path) -> Result<SyncState, String> {
    match pull_sync_v2(data_dir, output_dir).await {
        Ok(state) => Ok(state),
        Err(e) if v2_is_missing_table(&e) => pull_sync_state_v1(data_dir, output_dir).await,
        Err(e) if e.contains(NO_REMOTE_STATE) => {
            // Migration path: v2 tables exist but empty; try v1 blob once.
            match pull_sync_state_v1(data_dir, output_dir).await {
                Ok(state) => Ok(state),
                Err(e1) if e1.contains(NO_REMOTE_STATE) => Err(e),
                Err(e1) => Err(e1),
            }
        }
        Err(e) => Err(e),
    }
}

fn listen_along_code() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    const ALPH: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut v = n;
    let mut out = Vec::with_capacity(6);
    for _ in 0..6 {
        out.push(ALPH[(v % (ALPH.len() as u128)) as usize] as char);
        v /= ALPH.len() as u128;
    }
    out.into_iter().collect()
}

pub async fn listen_along_host_start(
    data_dir: &Path,
    mut payload: serde_json::Value,
) -> Result<String, String> {
    let session = valid_session(data_dir).await?;
    let code = listen_along_code();
    let now = now_ms();
    let obj = payload.as_object_mut().ok_or("invalid payload")?;
    obj.insert("code".into(), serde_json::Value::String(code.clone()));
    obj.insert(
        "host_user_id".into(),
        serde_json::Value::String(session.user_id.clone()),
    );
    obj.insert("updated_at".into(), serde_json::json!(now));
    obj.insert("expires_at".into(), serde_json::json!(now + 3_600_000));
    let request = http()?
        .post(format!("{}/rest/v1/listen_along_sessions", base_url()))
        .header("Prefer", "return=minimal")
        .header("Content-Type", "application/json")
        .json(&payload);
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("listen along start failed ({status}): {body}"));
    }
    Ok(code)
}

pub async fn listen_along_host_update(
    data_dir: &Path,
    code: &str,
    mut payload: serde_json::Value,
) -> Result<(), String> {
    let _session = valid_session(data_dir).await?;
    let now = now_ms();
    let obj = payload.as_object_mut().ok_or("invalid payload")?;
    obj.insert("updated_at".into(), serde_json::json!(now));
    obj.insert("expires_at".into(), serde_json::json!(now + 3_600_000));
    let request = http()?
        .patch(format!(
            "{}/rest/v1/listen_along_sessions?code=eq.{}",
            base_url(),
            code
        ))
        .header("Prefer", "return=minimal")
        .header("Content-Type", "application/json")
        .json(&payload);
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("listen along update failed ({status}): {body}"));
    }
    Ok(())
}

pub async fn listen_along_host_stop(data_dir: &Path, code: &str) -> Result<(), String> {
    let _session = valid_session(data_dir).await?;
    let request = http()?.delete(format!(
        "{}/rest/v1/listen_along_sessions?code=eq.{}",
        base_url(),
        code
    ));
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("listen along stop failed ({status}): {body}"));
    }
    Ok(())
}

pub async fn listen_along_get(
    data_dir: &Path,
    code: &str,
) -> Result<Option<serde_json::Value>, String> {
    let _session = valid_session(data_dir).await?;
    let request = http()?
        .get(format!(
            "{}/rest/v1/listen_along_sessions?code=eq.{}&select=*",
            base_url(),
            code
        ))
        .header("Accept", "application/json");
    let response = rest_headers(data_dir, request)
        .await?
        .send()
        .await
        .map_err(|e| format!("Could not reach Vynl Sync: {e}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("listen along get failed ({status}): {body}"));
    }
    let rows: Vec<serde_json::Value> = serde_json::from_str(&body)
        .map_err(|e| format!("Could not read listen along session: {e}"))?;
    Ok(rows.into_iter().next())
}
