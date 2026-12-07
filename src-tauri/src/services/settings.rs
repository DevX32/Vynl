use std::fs;
use std::path::Path;

use crate::commands::types::Settings;
use crate::services::util;
const DEFAULT_ACCENT_COLOR: &str = "#8685ef";
const DEFAULT_THEME: &str = "vynl";

crate::declare_file_mutex!();

fn is_valid_theme(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn is_valid_hex_color(s: &str) -> bool {
    let hex = match s.strip_prefix('#') {
        Some(rest) => rest,
        None => return false,
    };
    matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

const FIXED_FORMAT: crate::commands::types::AudioFormat = crate::commands::types::AudioFormat::Mp3;
const FIXED_BITRATE: i64 = 320;

fn clean_path_string(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{}", stripped);
    }
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        return stripped.to_string();
    }
    s
}
fn defaults() -> Settings {
    let music = dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Music")))
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let dir = music.join("Vynl");
    Settings {
        output_dir: clean_path_string(&dir),
        format: FIXED_FORMAT,
        bitrate: Some(FIXED_BITRATE),
        filename_pattern: "{track} - {title}".into(),
        overwrite: false,
        discord_rpc: true,
        confirm_matches: false,
        minimize_to_tray: false,
        accent_color: DEFAULT_ACCENT_COLOR.into(),
        theme: DEFAULT_THEME.into(),
        dynamic_accent: false,
        hardware_acceleration: true,
        launch_at_startup: false,
        display_name: String::new(),
        eq_enabled: false,
        eq_bands: crate::services::player::normalize_eq_bands(&[]),
        global_media_keys: true,
    }
}

fn settings_file(user_data_dir: &Path) -> std::path::PathBuf {
    user_data_dir.join("settings.json")
}

pub fn get_settings(user_data_dir: &Path) -> Settings {
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    get_settings_unlocked(user_data_dir)
}

pub fn set_settings(user_data_dir: &Path, patch: Settings) -> Result<Settings, String> {
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let current = get_settings_unlocked(user_data_dir);

    let output_dir = if patch.output_dir.is_empty() {
        current.output_dir
    } else {
        let abs = std::path::PathBuf::from(&patch.output_dir);
        if !abs.is_absolute() {
            return Err("output directory must be an absolute path".into());
        }
        let canonical = fs::canonicalize(&abs).unwrap_or(abs);
        if canonical.parent().is_none() {
            return Err("output directory must not be a filesystem root".into());
        }
        clean_path_string(&canonical)
    };

    let next = Settings {
        output_dir,
        format: patch.format,
        bitrate: Some(FIXED_BITRATE),
        filename_pattern: if patch.filename_pattern.is_empty() {
            current.filename_pattern
        } else {
            patch.filename_pattern
        },
        overwrite: patch.overwrite,
        discord_rpc: patch.discord_rpc,
        confirm_matches: patch.confirm_matches,
        minimize_to_tray: patch.minimize_to_tray,
        accent_color: if is_valid_hex_color(&patch.accent_color) {
            patch.accent_color
        } else {
            current.accent_color
        },
        theme: if is_valid_theme(&patch.theme) {
            patch.theme
        } else {
            current.theme
        },
        dynamic_accent: patch.dynamic_accent,
        hardware_acceleration: patch.hardware_acceleration,
        launch_at_startup: patch.launch_at_startup,
        display_name: patch.display_name,
        eq_enabled: patch.eq_enabled,
        eq_bands: crate::services::player::normalize_eq_bands(&patch.eq_bands),
        global_media_keys: patch.global_media_keys,
    };

    util::write_json(&settings_file(user_data_dir), &next)?;
    Ok(next)
}

fn get_settings_unlocked(user_data_dir: &Path) -> Settings {
    let Some(mut loaded) = util::read_json::<Settings>(&settings_file(user_data_dir)) else {
        return defaults();
    };
    let def = defaults();
    let default_output = def.output_dir.clone();
    if loaded.output_dir.is_empty() {
        loaded.output_dir = default_output.clone();
    } else {
        let abs = std::path::PathBuf::from(&loaded.output_dir);
        if !abs.is_absolute() {
            loaded.output_dir = default_output.clone();
        } else {
            let canonical = fs::canonicalize(&abs).unwrap_or(abs);
            if canonical.parent().is_none() {
                loaded.output_dir = default_output.clone();
            } else {
                loaded.output_dir = clean_path_string(&canonical);
            }
        }
    }
    if loaded.output_dir == default_output {
        let _ = fs::create_dir_all(&loaded.output_dir);
        if let Ok(canonical) = fs::canonicalize(&loaded.output_dir) {
            loaded.output_dir = clean_path_string(&canonical);
        }
    }
    if loaded.filename_pattern.is_empty() {
        loaded.filename_pattern = def.filename_pattern;
    }
    if !is_valid_hex_color(&loaded.accent_color) {
        loaded.accent_color = def.accent_color;
    }
    if !is_valid_theme(&loaded.theme) {
        loaded.theme = def.theme;
    }
    loaded.eq_bands = crate::services::player::normalize_eq_bands(&loaded.eq_bands);
    loaded.bitrate = Some(FIXED_BITRATE);
    loaded
}
