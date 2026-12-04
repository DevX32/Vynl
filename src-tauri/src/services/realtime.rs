use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tauri::{AppHandle, Emitter};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

static STOP_TX: OnceLock<Mutex<Option<tokio::sync::watch::Sender<bool>>>> = OnceLock::new();
fn stop_slot() -> &'static Mutex<Option<tokio::sync::watch::Sender<bool>>> {
    STOP_TX.get_or_init(|| Mutex::new(None))
}

fn supabase_url() -> String {
    option_env!("SUPABASE_URL")
        .unwrap_or("")
        .trim()
        .trim_end_matches('/')
        .to_string()
}
fn supabase_anon_key() -> String {
    option_env!("SUPABASE_ANON_KEY")
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn stop() {
    if let Ok(mut g) = stop_slot().lock()
        && let Some(tx) = g.take()
    {
        let _ = tx.send(true);
    }
}

pub fn is_running() -> bool {
    stop_slot()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|tx| !*tx.borrow()))
        .unwrap_or(false)
}

pub fn start(app: AppHandle, data_dir: PathBuf, access_token: String, user_id: String) {
    stop();
    let (tx, rx) = tokio::sync::watch::channel(false);
    if let Ok(mut g) = stop_slot().lock() {
        *g = Some(tx);
    }
    tauri::async_runtime::spawn(async move {
        run(app, data_dir, access_token, user_id, rx).await;
    });
}

pub fn ensure_started(app: AppHandle, data_dir: PathBuf, access_token: String, user_id: String) {
    if is_running() {
        return;
    }
    start(app, data_dir, access_token, user_id);
}

async fn run(
    app: AppHandle,
    data_dir: PathBuf,
    access_token: String,
    user_id: String,
    mut stop_rx: tokio::sync::watch::Receiver<bool>,
) {
    let base = supabase_url();
    let anon = supabase_anon_key();
    if base.is_empty() || anon.is_empty() {
        return;
    }
    let ws_base = base
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    let url = format!("{ws_base}/realtime/v1/websocket?apikey={anon}&vsn=1.0.0");
    let mut backoff = 2u64;
    loop {
        if *stop_rx.borrow() {
            break;
        }
        match connect_and_listen(
            &url,
            &anon,
            &access_token,
            &user_id,
            &app,
            &data_dir,
            &mut stop_rx,
        )
        .await
        {
            Ok(()) => backoff = 2,
            Err(e) => {
                log::warn!("[Vynl realtime] {e}");
            }
        }
        if *stop_rx.borrow() {
            break;
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(backoff)) => {}
            _ = stop_rx.changed() => { if *stop_rx.borrow() { break; } }
        }
        backoff = (backoff * 2).min(30);
    }
}

async fn connect_and_listen(
    url: &str,
    _anon: &str,
    access_token: &str,
    user_id: &str,
    app: &AppHandle,
    data_dir: &std::path::Path,
    stop_rx: &mut tokio::sync::watch::Receiver<bool>,
) -> Result<(), String> {
    let (ws, _) = connect_async(url)
        .await
        .map_err(|e| format!("connect: {e}"))?;
    let (mut write, mut read) = ws.split();

    let join = |topic: &str, table: &str, filter: Option<String>, refn: u32| {
        let mut change = json!({
            "event": "*",
            "schema": "public",
            "table": table,
        });
        if let Some(f) = filter {
            change["filter"] = json!(f);
        }
        json!({
            "topic": topic,
            "event": "phx_join",
            "payload": {
                "config": { "postgres_changes": [change] },
                "access_token": access_token
            },
            "ref": refn.to_string()
        })
    };

    let tables: [(&str, Option<String>); 5] = [
        ("sync_settings", Some(format!("user_id=eq.{user_id}"))),
        ("sync_playlists", Some(format!("user_id=eq.{user_id}"))),
        ("sync_playlist_items", Some(format!("user_id=eq.{user_id}"))),
        ("sync_taste", Some(format!("user_id=eq.{user_id}"))),
        ("listen_along_sessions", None),
    ];
    for (i, (t, filter)) in tables.iter().enumerate() {
        let topic = format!("realtime:public:{t}");
        let msg = join(&topic, t, filter.clone(), (i as u32) + 1);
        write
            .send(Message::Text(msg.to_string()))
            .await
            .map_err(|e| format!("send: {e}"))?;
    }

    let mut hb = tokio::time::interval(Duration::from_secs(25));
    let mut last_pull = std::time::Instant::now() - Duration::from_secs(60);
    loop {
        tokio::select! {
            _ = hb.tick() => {
                let hb_msg = json!({"topic":"phoenix","event":"heartbeat","payload":{},"ref":"hb"});
                write.send(Message::Text(hb_msg.to_string())).await.map_err(|e| format!("hb: {e}"))?;
            }
            _ = stop_rx.changed() => { if *stop_rx.borrow() { let _ = write.send(Message::Close(None)).await; return Ok(()); } }
            msg = read.next() => {
                let Some(msg) = msg else { return Err("closed".into()); };
                let msg = msg.map_err(|e| format!("ws: {e}"))?;
                let Message::Text(txt) = msg else { continue; };
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { continue; };
                let event = v.get("event").and_then(|e| e.as_str()).unwrap_or("");
                if event == "postgres_changes" || event == "INSERT" || event == "UPDATE" || event == "DELETE" {
                    let topic = v.get("topic").and_then(|t| t.as_str()).unwrap_or("");
                    if topic.contains("listen_along_sessions") {
                        let _ = app.emit("listen-along:changed", ());
                        continue;
                    }
                    if last_pull.elapsed() < Duration::from_secs(2) { continue; }
                    last_pull = std::time::Instant::now();
                    let app = app.clone();
                    let data_dir = data_dir.to_path_buf();
                    tauri::async_runtime::spawn(async move {
                        let output = match crate::commands::output_dir_from_settings(&app) {
                            Ok(p) => p, Err(_) => return,
                        };
                        if crate::services::sync::pull_sync_state(&data_dir, &output).await.is_ok() {
                            let _ = app.emit("sync:remote-changed", ());
                        }
                    });
                }
            }
        }
    }
}
