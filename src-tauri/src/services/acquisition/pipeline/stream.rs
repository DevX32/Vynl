use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tokio::io::AsyncWriteExt;

use super::super::CANCELLED_DOWNLOAD;

fn vynlmusic() -> &'static vynlmusic::YtMusic {
    static CLIENT: std::sync::OnceLock<vynlmusic::YtMusic> = std::sync::OnceLock::new();
    CLIENT.get_or_init(vynlmusic::YtMusic::anonymous)
}

fn video_id_from_url(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if host == "youtu.be" {
        let id = parsed.path().trim_start_matches('/').to_string();
        return (!id.is_empty()).then_some(id);
    }
    if host.contains("youtube.com") {
        if let Some(id) = parsed
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.to_string())
            && !id.is_empty()
        {
            return Some(id);
        }
        let p = parsed.path();
        for prefix in ["/shorts/", "/embed/"] {
            if let Some(rest) = p.strip_prefix(prefix) {
                let id = rest.trim_matches('/').to_string();
                if !id.is_empty() {
                    return Some(id);
                }
            }
        }
    }
    None
}

pub(super) fn find_stream_output(dir: &Path, download_key: &str) -> Option<PathBuf> {
    let prefix = format!("{download_key}.stream.");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(&prefix) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().is_none_or(|(t, _)| modified >= *t) {
            best = Some((modified, entry.path()));
        }
    }
    best.map(|(_, p)| p)
}

fn download_http_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

async fn download_range_part(
    url: &str,
    ua: &str,
    dest: &Path,
    start: u64,
    end: u64,
    written: &Arc<std::sync::atomic::AtomicU64>,
) -> Result<(), String> {
    let resp = download_http_client()
        .get(url)
        .header("User-Agent", ua)
        .header("Accept", "*/*")
        .header("Range", format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(format!("range unsupported: {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut got: u64 = 0;
    let expected = end - start + 1;
    let mut resp = resp;
    let started = std::time::Instant::now();
    loop {
        if started.elapsed() > std::time::Duration::from_secs(900) {
            return Err("download timed out".into());
        }
        let chunk =
            match tokio::time::timeout(std::time::Duration::from_secs(30), resp.chunk()).await {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => return Err("stream stalled".into()),
            };
        let Some(chunk) = chunk else { break };
        if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("cancelled".into());
        }
        got += chunk.len() as u64;
        written.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if got != expected {
        return Err(format!("range truncated: {got}/{expected} bytes"));
    }
    Ok(())
}

pub(super) async fn download_via_vynlmusic(
    url: &str,
    dest: &Path,
    progress: &(dyn Fn(f64) + Send + Sync),
) -> Result<(), String> {
    let id = video_id_from_url(url).ok_or_else(|| "not a supported track link".to_string())?;
    let format = vynlmusic()
        .best_audio(&id)
        .await
        .map_err(|e| e.to_string())?;
    let total = format.content_length.unwrap_or(0);

    if total >= 256 * 1024 {
        const PARTS: u64 = 4;
        let part_size = total / PARTS;
        let written = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let mut handles = Vec::new();
        let mut parts: Vec<PathBuf> = Vec::new();
        for i in 0..PARTS {
            let start = i * part_size;
            let end = if i == PARTS - 1 {
                total - 1
            } else {
                (i + 1) * part_size - 1
            };
            let part_path = dest.with_extension(format!("part{i}"));
            let url = format.url.clone();
            let ua = format.user_agent;
            let written = Arc::clone(&written);
            let p = part_path.clone();
            parts.push(part_path);
            handles.push(tokio::spawn(async move {
                download_range_part(&url, ua, &p, start, end, &written).await
            }));
        }
        let mut last_pct = -1.0f64;
        loop {
            let done = handles.iter().all(|h| h.is_finished());
            let bytes = written.load(Ordering::Relaxed);
            let pct = (bytes as f64 * 100.0 / total as f64).min(100.0);
            if pct - last_pct >= 1.0 {
                last_pct = pct;
                progress(pct);
            }
            if done {
                break;
            }
            if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                for h in &handles {
                    h.abort();
                }
                for p in &parts {
                    let _ = tokio::fs::remove_file(p).await;
                }
                let _ = tokio::fs::remove_file(dest).await;
                return Err("cancelled".into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        let mut ok = true;
        let mut err = String::new();
        for h in handles {
            match h.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    ok = false;
                    err = e;
                }
                Err(e) => {
                    ok = false;
                    err = e.to_string();
                }
            }
        }
        if ok {
            let mut out = tokio::fs::File::create(dest)
                .await
                .map_err(|e| e.to_string())?;
            for p in &parts {
                let mut f = tokio::fs::File::open(p).await.map_err(|e| e.to_string())?;
                tokio::io::copy(&mut f, &mut out)
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = tokio::fs::remove_file(p).await;
            }
            out.flush().await.map_err(|e| e.to_string())?;
            return Ok(());
        }
        for p in &parts {
            let _ = tokio::fs::remove_file(p).await;
        }
        let _ = tokio::fs::remove_file(dest).await;
        if err.contains("cancelled") || CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
    }

    let mut resp = download_http_client()
        .get(&format.url)
        .header("User-Agent", format.user_agent)
        .header("Accept", "*/*")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("stream request failed: {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut written: u64 = 0;
    let mut last_pct = -1.0f64;
    let started = std::time::Instant::now();
    loop {
        if started.elapsed() > std::time::Duration::from_secs(900) {
            return Err("download timed out".into());
        }
        let chunk =
            match tokio::time::timeout(std::time::Duration::from_secs(30), resp.chunk()).await {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => return Err("stream stalled".into()),
            };
        let Some(chunk) = chunk else { break };
        if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("cancelled".into());
        }
        written += chunk.len() as u64;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        if total > 0 {
            let pct = (written as f64 * 100.0 / total as f64).min(100.0);
            if pct - last_pct >= 1.0 {
                last_pct = pct;
                progress(pct);
            }
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if written == 0 {
        return Err("empty stream".into());
    }
    if total > 0 && written != total {
        return Err(format!("stream truncated: {written}/{total} bytes"));
    }
    Ok(())
}
