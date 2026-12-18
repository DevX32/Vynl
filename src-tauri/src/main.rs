#![windows_subsystem = "windows"]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    apply_hardware_acceleration();
    vynl_lib::run()
}

fn apply_hardware_acceleration() {
    let base = match dirs::data_dir() {
        Some(d) => d,
        None => return,
    };

    let paths = [
        base.join("dev.vynl").join("settings.json"),
        base.join("Vynl").join("settings.json"),
        base.join("vynl").join("settings.json"),
    ];

    for path in &paths {
        if !path.exists() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(path) else {
            continue;
        };
        if !raw.contains("\"hardwareAcceleration\"") {
            return;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if val.get("hardwareAcceleration").and_then(|v| v.as_bool()) == Some(false) {
            #[cfg(target_os = "windows")]
            unsafe {
                std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGS", "--disable-gpu")
            };
            #[cfg(target_os = "linux")]
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
            };
        }
        return;
    }
}
