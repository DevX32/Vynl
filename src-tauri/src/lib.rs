pub mod catalogue;
mod commands;
pub mod services;

use tauri::Manager;

#[cfg(target_os = "linux")]
mod gtk_log_filter {
    use std::ffi::CStr;
    use std::os::raw::{c_char, c_uint, c_void};

    type GLogFunc = extern "C" fn(*const c_char, c_uint, *const c_char, *mut c_void);

    unsafe extern "C" {
        fn g_log_set_handler(
            log_domain: *const c_char,
            log_levels: c_uint,
            log_func: GLogFunc,
            user_data: *mut c_void,
        ) -> c_uint;

        fn g_log_default_handler(
            log_domain: *const c_char,
            log_level: c_uint,
            message: *const c_char,
            user_data: *mut c_void,
        );
    }

    const G_LOG_LEVEL_CRITICAL: c_uint = 1 << 3;
    const G_LOG_FLAG_RECURSION: c_uint = 1 << 0;
    const G_LOG_FLAG_FATAL: c_uint = 1 << 1;

    extern "C" fn handler(
        log_domain: *const c_char,
        log_level: c_uint,
        message: *const c_char,
        user_data: *mut c_void,
    ) {
        if message.is_null() {
            return;
        }
        let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
        if text.contains("gtk_widget_get_scale_factor") && text.contains("GTK_IS_WIDGET") {
            return;
        }
        unsafe {
            g_log_default_handler(log_domain, log_level, message, user_data);
        }
    }

    pub fn install() {
        let domain = std::ffi::CString::new("Gtk").unwrap();
        unsafe {
            g_log_set_handler(
                domain.as_ptr(),
                G_LOG_LEVEL_CRITICAL | G_LOG_FLAG_RECURSION | G_LOG_FLAG_FATAL,
                handler,
                std::ptr::null_mut(),
            );
        }
    }
}

#[cfg(target_os = "windows")]
const APP_USER_MODEL_ID: &str = "vynl";

#[cfg(target_os = "windows")]
fn register_aumid() {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(APP_USER_MODEL_ID)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        SetCurrentProcessExplicitAppUserModelID(wide.as_ptr());
    }

    {
        use winreg::RegKey;
        use winreg::enums::*;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((key, _)) = hkcu.create_subkey_with_flags(
            format!("Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"),
            KEY_ALL_ACCESS | KEY_CREATE_SUB_KEY,
        ) {
            let _ = key.set_value("DisplayName", &"Vynl".to_string());
            if let Some(dir) = dirs::data_dir() {
                let dir = dir.join("vynl");
                if std::fs::create_dir_all(&dir).is_ok() {
                    let icon = dir.join("vynl.ico");
                    if std::fs::write(&icon, include_bytes!("../icons/icon.ico")).is_ok() {
                        let _ = key.set_value("IconUri", &icon.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
}

pub fn sync_launch_at_startup(app: &tauri::AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;

    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if let Err(error) = result {
        log::error!("could not update autostart: {error}");
    }
}

#[cfg(target_os = "windows")]
fn apply_window_effects(window: &tauri::WebviewWindow) {
    use window_vibrancy::{apply_acrylic, apply_blur, apply_mica};

    if let Err(error) = apply_acrylic(window, Some((0, 0, 0, 0))) {
        log::error!("acrylic unavailable: {error}");
        if let Err(error) = apply_mica(window, Some(true)) {
            log::error!("mica unavailable: {error}");
            if let Err(error) = apply_blur(window, Some((0, 0, 0, 0))) {
                log::error!("window blur unavailable: {error}");
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_effects(_window: &tauri::WebviewWindow) {}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn register_global_media_keys(app: tauri::AppHandle) {
    use crate::commands::types::MediaControlAction;
    use tauri::Emitter;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

    let shortcuts: &[(&str, MediaControlAction)] = &[
        ("MediaPlayPause", MediaControlAction::Toggle),
        ("MediaPlay", MediaControlAction::Play),
        ("MediaPause", MediaControlAction::Pause),
        ("MediaStop", MediaControlAction::Stop),
        ("MediaTrackNext", MediaControlAction::Next),
        ("MediaTrackPrevious", MediaControlAction::Previous),
        ("AudioVolumeUp", MediaControlAction::VolumeUp),
        ("AudioVolumeDown", MediaControlAction::VolumeDown),
        ("AudioVolumeMute", MediaControlAction::Mute),
    ];

    let gs = app.global_shortcut();
    for (accel, action) in shortcuts {
        let app_handle = app.clone();
        let action = action.clone();
        let accel_str = *accel;
        if let Err(error) = gs.on_shortcut(accel_str, move |_app, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let _ = app_handle.emit("vynl:media-control", action.clone());
        }) {
            log::error!("[vynl] global shortcut {accel_str} unavailable: {error}");
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn unregister_global_media_keys(app: tauri::AppHandle) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let _ = app.global_shortcut().unregister_all();
}

fn create_main_window(app: &tauri::AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(win) = app.get_webview_window("main") {
        return Some(win);
    }
    let win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
        .title("Vynl")
        .inner_size(1600.0, 900.0)
        .min_inner_size(900.0, 600.0)
        .center()
        .resizable(true)
        .maximizable(true)
        .decorations(false)
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .visible(false)
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = webview.show();
                let _ = webview.unminimize();
                let _ = webview.set_focus();
            }
        })
        .build()
        .ok()?;
    apply_window_effects(&win);
    Some(win)
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }
    let _ = create_main_window(app);
}

fn create_mini_window(app: &tauri::AppHandle) {
    if app.get_webview_window("mini").is_some() {
        return;
    }
    let _ = tauri::WebviewWindowBuilder::new(app, "mini", tauri::WebviewUrl::App("index.html#mini".into()))
        .title("Vynl")
        .inner_size(240.0, 240.0)
        .min_inner_size(240.0, 240.0)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .theme(Some(tauri::Theme::Dark))
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .transparent(true)
        .shadow(false)
        .build();
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ControlAction {
    action: String,
    value: Option<f64>,
    query: Option<String>,
}

static PENDING_CONTROL: std::sync::Mutex<Option<ControlAction>> = std::sync::Mutex::new(None);

fn queue_control_action(action: ControlAction) {
    *PENDING_CONTROL.lock().unwrap_or_else(|e| e.into_inner()) = Some(action);
}

#[tauri::command]
fn take_pending_control_action() -> Option<ControlAction> {
    PENDING_CONTROL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

#[tauri::command]
fn peek_pending_control_action() -> Option<ControlAction> {
    PENDING_CONTROL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn parse_control_url(raw: &str) -> Option<ControlAction> {
    let rest = raw
        .strip_prefix("vynl://control/")
        .or_else(|| raw.strip_prefix("vynl://control?"))
        .or_else(|| raw.strip_prefix("vynl://control"))
        .or_else(|| raw.strip_prefix("vynl://"))?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let action = path.trim_matches('/').to_ascii_lowercase();
    if action.is_empty() || action == "pair" {
        return None;
    }
    let mut value = None;
    let mut q = None;
    for part in query.split('&') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k {
            "value" | "level" | "position" | "ms" => value = v.parse::<f64>().ok(),
            "q" | "query" => q = Some(url_decode(v)),
            _ => {}
        }
    }
    Some(ControlAction {
        action,
        value,
        query: q,
    })
}

fn url_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((a << 4) | b);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn handle_vynl_url(app: &tauri::AppHandle, raw: &str, queue_control: bool) {
    if raw.starts_with("vynl://pair") {
        crate::services::mobile_sync::queue_pair_url(raw.to_string());
        return;
    }
    if let Some(action) = parse_control_url(raw) {
        if queue_control {
            queue_control_action(action.clone());
        }
        use tauri::Emitter;
        let _ = app.emit("vynl-control", action);
    }
}

pub fn run() {
    #[cfg(target_os = "windows")]
    register_aumid();

    #[cfg(target_os = "linux")]
    gtk_log_filter::install();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let url = argv.iter().find(|a| a.starts_with("vynl://")).map(|s| s.to_string());
            if !url.as_deref().is_some_and(|u| parse_control_url(u).is_some()) {
                show_main_window(app);
            }
            if let Some(url) = url {
                handle_vynl_url(app, &url, false);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
                .max_file_size(500_000)
                .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
                .build(),
        )
        .plugin(tauri_plugin_global_shortcut::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            create_mini_window(app.handle());
            if let Some(win) = app.get_webview_window("main") {
                apply_window_effects(&win);
                let _ = win.show();
                let _ = win.set_focus();
            }
            if let Some(url) = std::env::args().find(|a| a.starts_with("vynl://")) {
                handle_vynl_url(app.handle(), &url, true);
            }
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                #[cfg(any(target_os = "linux", all(debug_assertions, target_os = "windows")))]
                if let Err(error) = app.deep_link().register_all() {
                    log::error!("could not register deep link schemes: {error}");
                }
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    if let Some(url) = event
                        .urls()
                        .into_iter()
                        .find(|u| u.as_str().starts_with("vynl://"))
                    {
                        let is_control = parse_control_url(url.as_str()).is_some();
                        handle_vynl_url(&handle, url.as_str(), false);
                        if !is_control {
                            show_main_window(&handle);
                        }
                    }
                });
            }
            app.manage(commands::AppState::default());

            app.manage(crate::services::app::update::UpdateState::default());

            app.manage(crate::services::integrations::media_controls::start(
                app.handle().clone(),
            ));

            {
                let app_handle = app.handle().clone();
                let _ = ctrlc::set_handler(move || {
                    if let Some(win) = app_handle.get_webview_window("main") {
                        let _ = win.destroy();
                    }
                    if let Ok(rt) = tokio::runtime::Runtime::new() {
                        rt.block_on(crate::services::acquisition::cancel_download());
                    }
                    app_handle.exit(0);
                });
            }

            let user_data = app.path().app_data_dir().unwrap_or_default();
            let settings = crate::services::app::settings::get_settings(&user_data);
            crate::services::local::playlists::migrate_legacy_playlists(
                &user_data,
                std::path::Path::new(&settings.output_dir),
            );
            {
                let user_data = user_data.clone();
                let settings = settings.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    match crate::services::local::export::maybe_auto_backup(&settings, &user_data) {
                        Ok(Some(path)) => {
                            log::info!("[Vynl] auto backup saved: {}", path.display())
                        }
                        Ok(None) => {}
                        Err(e) => log::warn!("[Vynl] auto backup failed: {e}"),
                    }
                });
            }
            {
                let allow = |path: &std::path::Path| {
                    if let Err(error) = app.asset_protocol_scope().allow_directory(path, true) {
                        log::error!(
                            "could not allow asset access to {}: {error}",
                            path.display()
                        );
                    }
                };
                allow(&user_data);
                let output = std::path::PathBuf::from(&settings.output_dir);
                if output.is_dir() {
                    allow(&output);
                }
                if let Some(cache) = dirs::cache_dir() {
                    allow(&cache);
                }
            }

            crate::services::app::tools::remove_unused_binaries(&user_data);

            let catalogued = crate::services::catalogue::init(&user_data);
            if let Err(error) = &catalogued {
                log::error!("catalogue unavailable: {error}");
            }

            sync_launch_at_startup(app.handle(), settings.launch_at_startup);

            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if settings.global_media_keys {
                register_global_media_keys(app.handle().clone());
            }
            crate::services::player::set_app_handle(app.handle());
            crate::services::player::set_eq(settings.eq_enabled, &settings.eq_bands);

            {
                let ud = user_data.clone();
                tauri::async_runtime::spawn(async move {
                    crate::services::mobile_sync::ensure_started_on_boot(&ud).await;
                });
            }

            tauri::async_runtime::spawn(async move {
                let _ = crate::services::integrations::internal::warm_session().await;
            });

            {
                let state = app.state::<commands::AppState>();
                let mut guard = state.settings.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(settings);
            }

            let show_item = tauri::menu::MenuBuilder::new(app)
                .item(
                    &tauri::menu::MenuItemBuilder::new("Show Vynl")
                        .id("show")
                        .build(app)?,
                )
                .item(
                    &tauri::menu::MenuItemBuilder::new("Quit")
                        .id("quit")
                        .build(app)?,
                )
                .build()?;

            let icon = app.default_window_icon().cloned();
            let mut tray_builder = tauri::tray::TrayIconBuilder::new();
            if let Some(icon) = icon {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder
                .menu(&show_item)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        show_main_window(app);
                    }
                    "quit" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.destroy();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        show_main_window(app);
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                let app = window.app_handle();
                let should_minimize = {
                    let state = app.state::<commands::AppState>();
                    let guard = state.settings.lock().unwrap_or_else(|e| e.into_inner());
                    guard.as_ref().map(|s| s.minimize_to_tray).unwrap_or(false)
                };
                if should_minimize {
                    api.prevent_close();
                    let _ = window.destroy();
                } else {
                    app.exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            take_pending_control_action,
            peek_pending_control_action,
            commands::search_tracks,
            commands::catalogue_search,
            commands::catalogue_cover,
            commands::catalogue_album,
            commands::catalogue_artist,
            commands::catalogue_playlist,
            commands::catalogue_playlist_page,
            commands::catalogue_prebuffer,
            commands::catalogue_discard_prebuffer,
            commands::catalogue_stream,
            commands::catalogue_crossfade_stream,
            commands::catalogue_seek_stream,
            commands::catalogue_add_to_playlist,
            commands::catalogue_download_tracks,
            commands::cancel_download,
            commands::catalogue_save_to_playlist,
            commands::catalogue_taste,
            commands::import_stream_playlist,
            commands::pick_m3u_collection,
            commands::resolve,
            commands::cancel_stream_import,
            commands::export_backup,
            commands::import_backup,
            commands::get_settings,
            commands::set_settings,
            commands::pick_output_folder,
            commands::get_eq_design,
            commands::get_mobile_sync_status,
            commands::set_mobile_sync_enabled,
            commands::rotate_mobile_sync_pin,
            commands::take_pending_mobile_pair_url,
            commands::taste_load,
            commands::taste_save,
            commands::get_tools,
            commands::check_tool_updates,
            commands::install_tool,
            commands::delete_library_track,
            commands::delete_all_library_tracks,
            commands::get_library,
            commands::list_playlists,
            commands::get_playlist,
            commands::create_playlist,
            commands::reorder_playlists,
            commands::rename_playlist,
            commands::delete_playlist,
            commands::add_to_playlist,
            commands::remove_from_playlist,
            commands::move_in_playlist,
            commands::set_playlist_cover,
            commands::save_playlist_cover,
            commands::lyrics_local,
            commands::lyrics_fetch,
            commands::lyrics_embed,
            commands::lyrics_save,
            commands::lyrics_clear,
            commands::lyrics_search,
            commands::lyrics_translate,
            commands::rpc_update,
            commands::media_update,
            commands::media_controls_ready,
            commands::save_now_playing,
            commands::load_now_playing,
            commands::clear_now_playing,
            commands::check_app_update,
            commands::install_app_update,
            commands::player_play,
            commands::player_crossfade,
            commands::player_stop,
            commands::player_pause,
            commands::player_resume,
            commands::player_seek,
            commands::player_set_volume,
            commands::player_set_speed,
            commands::player_set_replay_gain,
            commands::library_read_tags,
            commands::library_write_tags,
            commands::player_get_position,
            commands::player_is_playing,
            commands::cache_remote_audio,
            commands::clear_audio_cache,
            commands::clear_storage_cache,
            commands::downloads_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
