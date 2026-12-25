pub mod phone;
mod server;
pub(crate) mod tls;

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, RwLock, oneshot};

use crate::commands::types::{LibraryTrack, Playlist};
use crate::services::{
    common::util,
    local::{library, playlists},
    system::settings,
};

pub use server::MobileCatalogTrack;
pub use server::MobilePlaylistDto;
pub use server::MobileSyncManifestEntry;

pub const DEFAULT_PORT: u16 = 17865;

const MDNS_SERVICE_TYPE: &str = "_vynl._tcp.local.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncConfig {
    pub enabled: bool,
    pub port: u16,
    pub pairing_pin: String,
    pub api_token: String,
}

impl Default for MobileSyncConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            pairing_pin: generate_pin(),
            api_token: generate_token(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncStatus {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub pairing_pin: String,
    pub lan_addresses: Vec<String>,
    pub pair_urls: Vec<String>,
    pub hostname: Option<String>,
    pub qr_svg: Option<String>,
    pub fingerprint: Option<String>,
}

struct Runtime {
    stop: Option<oneshot::Sender<()>>,
    join: Option<tokio::task::JoinHandle<Result<(), String>>>,
    mdns: Option<mdns_sd::ServiceDaemon>,
    user_data: PathBuf,
    state: Option<server::SharedState>,
}

static RUNTIME: Lazy<Mutex<Runtime>> = Lazy::new(|| {
    Mutex::new(Runtime {
        stop: None,
        join: None,
        mdns: None,
        user_data: PathBuf::new(),
        state: None,
    })
});

fn config_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("mobile_sync.json")
}

fn generate_pin() -> String {
    let n = (uuid::Uuid::new_v4().as_u128() % 100_000_000) as u32;
    format!("{n:08}")
}

fn generate_token() -> String {
    format!(
        "{}{}",
        hex::encode(uuid::Uuid::new_v4().as_bytes()),
        hex::encode(uuid::Uuid::new_v4().as_bytes())
    )
}

pub fn load_config(user_data_dir: &Path) -> MobileSyncConfig {
    util::read_json(&config_path(user_data_dir)).unwrap_or_default()
}

fn save_config(user_data_dir: &Path, cfg: &MobileSyncConfig) -> Result<(), String> {
    util::write_json(&config_path(user_data_dir), cfg)
}

pub fn list_lan_addresses() -> Vec<String> {
    let mut preferred: Vec<String> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    let mut link_local: Vec<String> = Vec::new();

    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0")
        && socket.connect("8.8.8.8:80").is_ok()
        && let Ok(local) = socket.local_addr()
        && let IpAddr::V4(v4) = local.ip()
        && !v4.is_loopback()
    {
        preferred.push(v4.to_string());
    }

    for ip in interface_ipv4s() {
        let s = ip.to_string();
        if preferred.contains(&s) || others.contains(&s) || link_local.contains(&s) {
            continue;
        }
        if ip.is_link_local() {
            link_local.push(s);
        } else {
            others.push(s);
        }
    }

    if let Ok(host) = hostname()
        && let Ok(iter) = dns_lookup(&host)
    {
        for ip in iter {
            if let IpAddr::V4(v4) = ip {
                let s = v4.to_string();
                if v4.is_loopback()
                    || preferred.contains(&s)
                    || others.contains(&s)
                    || link_local.contains(&s)
                {
                    continue;
                }
                if v4.is_link_local() {
                    link_local.push(s);
                } else {
                    others.push(s);
                }
            }
        }
    }

    others.sort();
    link_local.sort();
    preferred.extend(others);
    preferred.extend(link_local);
    preferred
}

fn interface_ipv4s() -> Vec<std::net::Ipv4Addr> {
    #[cfg(windows)]
    {
        windows_interface_ipv4s()
    }
    #[cfg(not(windows))]
    {
        unix_interface_ipv4s()
    }
}

#[cfg(windows)]
fn windows_interface_ipv4s() -> Vec<std::net::Ipv4Addr> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct SOCKET_ADDRESS {
        lpSockaddr: *mut SOCKADDR,
        iSockaddrLength: i32,
    }
    #[repr(C)]
    #[allow(non_snake_case, clippy::upper_case_acronyms)]
    struct SOCKADDR {
        sa_family: u16,
        sa_data: [u8; 14],
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct IP_ADAPTER_UNICAST_ADDRESS {
        Length: u32,
        Flags: u32,
        Next: *mut IP_ADAPTER_UNICAST_ADDRESS,
        Address: SOCKET_ADDRESS,
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct IP_ADAPTER_ADDRESSES {
        Length: u32,
        IfIndex: u32,
        Next: *mut IP_ADAPTER_ADDRESSES,
        AdapterName: *mut i8,
        FirstUnicastAddress: *mut IP_ADAPTER_UNICAST_ADDRESS,
    }
    unsafe extern "system" {
        fn GetAdaptersAddresses(
            Family: u32,
            Flags: u32,
            Reserved: *mut std::ffi::c_void,
            AdapterAddresses: *mut IP_ADAPTER_ADDRESSES,
            SizePointer: *mut u32,
        ) -> u32;
    }

    const AF_UNSPEC: u32 = 0;
    const AF_INET: u16 = 2;
    const GAA_FLAG_SKIP_ANYCAST: u32 = 0x0002;
    const GAA_FLAG_SKIP_MULTICAST: u32 = 0x0004;
    const GAA_FLAG_SKIP_DNS_SERVER: u32 = 0x0008;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buf: Vec<u8> = vec![0; size as usize];
    let mut ret = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC,
            flags,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES,
            &mut size,
        )
    };
    if ret == ERROR_BUFFER_OVERFLOW {
        buf = vec![0; size as usize];
        ret = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC,
                flags,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES,
                &mut size,
            )
        };
    }
    if ret != 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES;
    unsafe {
        while !cur.is_null() {
            let adapter = &*cur;
            let mut ua = adapter.FirstUnicastAddress;
            while !ua.is_null() {
                let addr = &*ua;
                let sa = addr.Address.lpSockaddr;
                if !sa.is_null() && (*sa).sa_family == AF_INET && addr.Address.iSockaddrLength >= 8
                {
                    let bytes = (*sa).sa_data;
                    let ip = std::net::Ipv4Addr::new(bytes[2], bytes[3], bytes[4], bytes[5]);
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        out.push(ip);
                    }
                }
                ua = addr.Next;
            }
            cur = adapter.Next;
        }
    }
    out
}

#[cfg(not(windows))]
fn unix_interface_ipv4s() -> Vec<std::net::Ipv4Addr> {
    let mut out = Vec::new();
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 {
            return out;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null() {
                let family = (*ifa.ifa_addr).sa_family as i32;
                if family == libc::AF_INET {
                    let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = std::net::Ipv4Addr::from(u32::from_be(sa.sin_addr.s_addr));
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        out.push(ip);
                    }
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    out
}

fn hostname() -> Result<String, String> {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetComputerNameW(lpBuffer: *mut u16, nSize: *mut u32) -> i32;
        }
        let mut size: u32 = 256;
        let mut buf = vec![0u16; size as usize];
        let ok = unsafe { GetComputerNameW(buf.as_mut_ptr(), &mut size) };
        if ok == 0 {
            return Err("GetComputerNameW failed".into());
        }
        Ok(String::from_utf16_lossy(&buf[..size as usize]))
    }
    #[cfg(not(windows))]
    {
        let mut buf = [0u8; 256];
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut _, buf.len()) };
        if ok != 0 {
            return Err("gethostname failed".into());
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8(buf[..end].to_vec()).map_err(|e| e.to_string())
    }
}

fn dns_lookup(host: &str) -> Result<Vec<IpAddr>, String> {
    use std::net::ToSocketAddrs;
    let mut out = Vec::new();
    for addr in format!("{host}:0")
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
    {
        out.push(addr.ip());
    }
    Ok(out)
}

fn mdns_label() -> Option<String> {
    let raw = hostname().ok()?;
    let mut label: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    while label.starts_with('-') {
        label.remove(0);
    }
    while label.ends_with('-') {
        label.pop();
    }
    if label.is_empty() {
        None
    } else {
        Some(label.chars().take(15).collect())
    }
}

pub fn mdns_hostname() -> Option<String> {
    mdns_label().map(|l| format!("{l}.local"))
}

fn start_mdns(port: u16) -> Option<mdns_sd::ServiceDaemon> {
    let label = mdns_label()?;
    let daemon = mdns_sd::ServiceDaemon::new().ok()?;
    let mut registered = false;

    for ip in list_lan_addresses() {
        let info = mdns_sd::ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &label,
            &format!("{label}.local."),
            &ip,
            port,
            &[] as &[(&str, &str)],
        );
        if let Ok(info) = info
            && daemon.register(info).is_ok()
        {
            registered = true;
        }
    }

    if registered {
        log::warn!("[mobile_sync] advertising {label}.local:{port} over mDNS");
        Some(daemon)
    } else {
        let _ = daemon.shutdown();
        None
    }
}

static PENDING_PAIR_URL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn queue_pair_url(url: String) {
    if let Ok(mut slot) = PENDING_PAIR_URL.lock() {
        *slot = Some(url);
    }
}

pub fn take_pending_pair_url() -> Option<String> {
    PENDING_PAIR_URL
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

fn pairing_payload(hosts: &[String], port: u16, pin: &str, fingerprint: &str) -> String {
    let primary = hosts.first().map(String::as_str).unwrap_or_default();
    let mut payload = format!("vynl://pair?h={primary}&p={port}&pin={pin}&fp={fingerprint}");
    if hosts.len() > 1 {
        payload.push_str(&format!("&a={}", hosts[1..].join(",")));
    }
    payload
}

fn qr_for_payload(payload: &str) -> Option<String> {
    use qrcode::QrCode;
    use qrcode::render::svg;
    let code = QrCode::new(payload.as_bytes()).ok()?;
    Some(
        code.render::<svg::Color>()
            .min_dimensions(180, 180)
            .dark_color(svg::Color("#111111"))
            .light_color(svg::Color("#ffffff"))
            .build(),
    )
}

pub fn status(user_data_dir: &Path, running: bool) -> MobileSyncStatus {
    let cfg = load_config(user_data_dir);
    let addresses = list_lan_addresses();
    let hostname = mdns_hostname();
    let mut hosts: Vec<String> = Vec::new();
    if let Some(mdns) = &hostname {
        hosts.push(mdns.trim_end_matches(".local").to_string());
    }
    for address in &addresses {
        if !hosts.contains(address) {
            hosts.push(address.clone());
        }
    }
    let urls: Vec<String> = hosts
        .iter()
        .map(|host| format!("https://{host}:{}", cfg.port))
        .collect();

    let fingerprint = tls::fingerprint(user_data_dir);
    let qr_svg = fingerprint
        .as_deref()
        .and_then(|fp| qr_for_payload(&pairing_payload(&hosts, cfg.port, &cfg.pairing_pin, fp)));
    MobileSyncStatus {
        enabled: cfg.enabled,
        running,
        port: cfg.port,
        pairing_pin: cfg.pairing_pin,
        lan_addresses: addresses,
        pair_urls: urls,
        hostname,
        qr_svg,
        fingerprint,
    }
}

pub async fn is_running() -> bool {
    RUNTIME.lock().await.stop.is_some()
}

pub async fn get_status(user_data_dir: &Path) -> MobileSyncStatus {
    let running = is_running().await;
    status(user_data_dir, running)
}

pub async fn set_enabled(user_data_dir: &Path, enabled: bool) -> Result<MobileSyncStatus, String> {
    let mut cfg = load_config(user_data_dir);
    cfg.enabled = enabled;
    if cfg.pairing_pin.is_empty() {
        cfg.pairing_pin = generate_pin();
    }
    if cfg.api_token.is_empty() {
        cfg.api_token = generate_token();
    }
    if cfg.port == 0 {
        cfg.port = DEFAULT_PORT;
    }
    save_config(user_data_dir, &cfg)?;

    if enabled {
        start(user_data_dir).await?;
    } else {
        stop().await;
    }
    Ok(get_status(user_data_dir).await)
}

pub async fn rotate_pin(user_data_dir: &Path) -> Result<MobileSyncStatus, String> {
    let mut cfg = load_config(user_data_dir);
    cfg.pairing_pin = generate_pin();
    cfg.api_token = generate_token();
    save_config(user_data_dir, &cfg)?;
    if cfg.enabled {
        stop().await;
        start(user_data_dir).await?;
    }
    Ok(get_status(user_data_dir).await)
}

fn resolve_output_root(user_data_dir: &Path) -> PathBuf {
    let settings = settings::get_settings(user_data_dir);
    let output = PathBuf::from(&settings.output_dir);
    if output.as_os_str().is_empty() {
        return PathBuf::new();
    }
    if std::fs::create_dir_all(&output).is_err() {
        return PathBuf::new();
    }
    output.canonicalize().unwrap_or_default()
}

pub async fn refresh_output_root(user_data_dir: &Path) {
    let state = { RUNTIME.lock().await.state.clone() };
    let Some(state) = state else {
        return;
    };
    let output_root = resolve_output_root(user_data_dir);
    *state.output_root.write().await = output_root;
}

pub async fn start(user_data_dir: &Path) -> Result<(), String> {
    let cfg = load_config(user_data_dir);
    if !cfg.enabled {
        return Ok(());
    }

    let mut rt = RUNTIME.lock().await;
    if rt.stop.is_some() {
        return Ok(());
    }

    let (tx, rx) = oneshot::channel::<()>();
    let user_data = user_data_dir.to_path_buf();
    let port = if cfg.port == 0 {
        DEFAULT_PORT
    } else {
        cfg.port
    };
    let pin = cfg.pairing_pin.clone();
    let token = cfg.api_token.clone();

    let output_root = resolve_output_root(user_data_dir);

    let state = Arc::new(server::AppStateInner {
        user_data: user_data.clone(),
        output_root: RwLock::new(output_root),
        pin: Mutex::new(pin),
        token: Mutex::new(token),
        attempts: Mutex::new(HashMap::new()),
        global_pair_failures: Mutex::new((0, 0)),
        tracks: RwLock::new(None),
        tracks_load: Mutex::new(()),
        manifest: RwLock::new(None),
        manifest_load: Mutex::new(()),
        next_generation: std::sync::atomic::AtomicU64::new(0),
    });

    let listener = std::net::TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("Port {port} is not available: {e}"))?;

    let serve_user_data = user_data.clone();
    let serve_state = state.clone();
    let task =
        tokio::spawn(
            async move { server::serve(listener, &serve_user_data, serve_state, rx).await },
        );

    rt.stop = Some(tx);
    rt.join = Some(task);
    rt.mdns = start_mdns(port);
    rt.user_data = user_data;
    rt.state = Some(state);
    Ok(())
}

pub async fn stop() {
    let (join, mdns) = {
        let mut rt = RUNTIME.lock().await;
        if let Some(tx) = rt.stop.take() {
            let _ = tx.send(());
        }
        rt.state = None;
        (rt.join.take(), rt.mdns.take())
    };
    if let Some(join) = join {
        let _ = tokio::time::timeout(Duration::from_secs(3), join).await;
    }
    if let Some(daemon) = mdns {
        let _ = daemon.shutdown();
    }
}

pub async fn ensure_started_on_boot(user_data_dir: &Path) {
    let cfg = load_config(user_data_dir);
    if cfg.enabled {
        let _ = start(user_data_dir).await;
    }
}

pub fn load_library_tracks(user_data: &Path) -> Vec<LibraryTrack> {
    if let Some(cached) = library::load_cache(user_data)
        && !cached.is_empty()
    {
        return cached;
    }
    let settings = settings::get_settings(user_data);
    let output = PathBuf::from(&settings.output_dir);
    library::scan_cached_library(&output, user_data).0
}

pub fn load_playlists(user_data: &Path) -> Vec<Playlist> {
    playlists::list_playlists(user_data)
        .into_iter()
        .filter_map(|meta| playlists::get_playlist(user_data, &meta.id))
        .filter(|playlist| playlist.id != crate::services::local::playlists::LIKED_PLAYLIST_ID)
        .collect()
}
