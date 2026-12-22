mod cache;
mod fetch;
mod parse;
mod providers;
mod search;
mod search_providers;

pub use cache::{clear_memory_caches, clear_path_lyrics, path_lyrics, save_path_lyrics};
pub use fetch::fetch_lyrics_with_cache;
pub use parse::{is_lrc, is_ttml, lyrics_kind, translate_lines};
pub use search::search_lyrics;

use crate::commands::types::{LyricsKind, LyricsResult};
use std::fs;
use std::path::{Path, PathBuf};

pub fn sidecar_path(file: &str, ext: &str) -> PathBuf {
    let p = Path::new(file);
    let parent = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
    parent.join("lyrics").join(format!("{}.{}", stem, ext))
}

pub fn legacy_sidecar_path(file: &str, ext: &str) -> PathBuf {
    let p = Path::new(file);
    let parent = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
    parent.join(format!("{}.{}", stem, ext))
}

pub fn local_lyrics(file: &str) -> Option<LyricsResult> {
    for kind in &["ttml", "lrc", "txt"] {
        for p in [sidecar_path(file, kind), legacy_sidecar_path(file, kind)] {
            match fs::read_to_string(&p) {
                Ok(text) if !text.trim().is_empty() => {
                    let lyrics_kind = match *kind {
                        "lrc" => crate::commands::types::LyricsKind::Lrc,
                        "ttml" => crate::commands::types::LyricsKind::Ttml,
                        _ => crate::commands::types::LyricsKind::Txt,
                    };
                    return Some(LyricsResult {
                        kind: lyrics_kind,
                        text,
                        source: crate::commands::types::LyricsSource::Local,
                        file: Some(p.to_string_lossy().to_string()),
                        translation: None,
                    });
                }
                _ => continue,
            }
        }
    }
    None
}

pub fn remove_stale_sidecars(file: &str, ext: &str) {
    for other in ["ttml", "lrc", "txt"] {
        if other == ext {
            continue;
        }
        let _ = fs::remove_file(sidecar_path(file, other));
    }
}

pub fn save_manual_lyrics(file: &str, kind: LyricsKind, text: &str) -> Result<(), String> {
    let ext = match kind {
        LyricsKind::Lrc => "lrc",
        LyricsKind::Ttml => "ttml",
        LyricsKind::Txt => "txt",
    };

    let path = sidecar_path(file, ext);
    if text.trim().is_empty() {
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(legacy_sidecar_path(file, ext));
        return Ok(());
    }
    let Some(parent) = path.parent() else {
        return Err("Could not resolve lyrics directory".into());
    };
    fs::create_dir_all(parent).map_err(|e| format!("Could not create lyrics directory: {e}"))?;

    let temp = path.with_extension(format!(
        "{ext}.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&temp, text).map_err(|e| format!("Could not save lyrics: {e}"))?;
    if let Err(err) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not save lyrics: {err}"));
    }

    remove_stale_sidecars(file, ext);

    Ok(())
}

pub fn clear_manual_lyrics(file: &str) -> Result<(), String> {
    for ext in ["lrc", "ttml", "txt"] {
        let _ = fs::remove_file(sidecar_path(file, ext));
        let _ = fs::remove_file(legacy_sidecar_path(file, ext));
    }
    Ok(())
}

pub fn embed_lyrics(file: &str, text: &str) -> Result<(), String> {
    crate::services::media::audio::embed_lyrics(Path::new(file), text)
}
