mod auth;
mod handlers;
mod helpers;
mod range;

use std::path::Path;
use std::time::Duration;

use axum::middleware;
use axum::routing::{get, post};
use axum::{Json, Router};
use tokio::sync::oneshot;

pub(crate) use helpers::{AppStateInner, SharedState};
pub use helpers::{MobileCatalogTrack, MobilePlaylistDto, MobileSyncManifestEntry};
pub(crate) use range::serve_file_with_range;

pub async fn serve(
    listener: std::net::TcpListener,
    user_data: &Path,
    state: SharedState,
    stop: oneshot::Receiver<()>,
) -> Result<(), String> {
    let app = Router::new()
        .route("/pair", post(auth::pair))
        .route("/v1/catalog", get(handlers::catalog))
        .route("/v1/playlists", get(handlers::playlists_handler))
        .route("/v1/playlists/{id}/cover", get(handlers::playlist_cover))
        .route("/v1/sync-manifest", get(handlers::sync_manifest))
        .route("/v1/tracks/{id}/audio", get(handlers::track_audio))
        .route("/v1/tracks/{id}/cover", get(handlers::track_cover))
        .route(
            "/v1/tracks/{id}/synced-lyrics",
            get(handlers::track_synced_lyrics),
        )
        .merge(crate::services::mobile_sync::phone::router())
        .route(
            "/health",
            get(|| async { Json(serde_json::json!({"ok": true})) }),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state);

    let identity = super::tls::ensure_identity(user_data)?;
    let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
        &identity.cert_path,
        &identity.key_path,
    )
    .await
    .map_err(|e| format!("could not load the sync certificate: {e}"))?;
    let handle = axum_server::Handle::new();
    let shutdown = handle.clone();
    tokio::spawn(async move {
        let _ = stop.await;
        shutdown.graceful_shutdown(Some(Duration::from_secs(3)));
    });

    axum_server::from_tcp_rustls(listener, config)
        .map_err(|e| format!("could not start the sync server: {e}"))?
        .handle(handle)
        .serve(app.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .await
        .map_err(|e| e.to_string())
}
