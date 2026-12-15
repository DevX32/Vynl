use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;

const API: &str = "https://api.genius.com";

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn client() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent(concat!("Vynl/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default()
    })
}

fn cache() -> &'static Mutex<HashMap<String, String>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

async fn get_json(url: String, token: &str, query: &[(&str, &str)]) -> Option<Value> {
    client()
        .get(url)
        .query(query)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json::<Value>()
        .await
        .ok()
}

fn token_from_dotenv() -> Option<String> {
    let mut dirs = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            dirs.push(parent.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.to_path_buf());
    }
    for dir in dirs {
        let Ok(env) = std::fs::read_to_string(dir.join(".env")) else {
            continue;
        };
        for line in env.lines() {
            let line = line.trim();
            let Some(value) = line.strip_prefix("VYNL_GENIUS_TOKEN=") else {
                continue;
            };
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn token() -> Option<String> {
    if let Ok(value) = std::env::var("VYNL_GENIUS_TOKEN") {
        let value = value.trim().to_string();
        if !value.is_empty() {
            return Some(value);
        }
    }
    token_from_dotenv()
}

pub async fn artist_bio(name: &str) -> Option<String> {
    let token = token()?;
    let key = normalize(name);
    if token.is_empty() || key.is_empty() {
        return None;
    }
    if let Ok(hit) = cache().lock()
        && let Some(bio) = hit.get(&key)
    {
        return Some(bio.clone());
    }

    let search = get_json(format!("{API}/search"), &token, &[("q", name)]).await?;
    let hits = search["response"]["hits"].as_array()?;
    let artist_id = hits
        .iter()
        .filter_map(|hit| hit["result"]["primary_artist"].as_object())
        .find(|artist| {
            artist
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|candidate| normalize(candidate) == key)
        })
        .or_else(|| {
            hits.iter()
                .filter_map(|hit| hit["result"]["primary_artist"].as_object())
                .next()
        })?
        .get("id")?
        .as_u64()?;

    let detail = get_json(
        format!("{API}/artists/{artist_id}"),
        &token,
        &[("text_format", "plain")],
    )
    .await?;
    let bio = detail["response"]["artist"]["description"]["plain"]
        .as_str()?
        .trim();
    if bio.is_empty() || bio == "?" {
        return None;
    }

    let bio = bio.to_string();
    if let Ok(mut cache) = cache().lock() {
        if cache.len() >= 512 {
            cache.clear();
        }
        cache.insert(key, bio.clone());
    }
    Some(bio)
}
