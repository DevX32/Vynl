use std::path::{Path, PathBuf};

use serde_json::Value;

const STATS_FILE: &str = "vynl.stats.v1.json";

pub fn stats_path(user_data: &Path) -> PathBuf {
    user_data.join(STATS_FILE)
}

pub fn load(user_data: &Path) -> Option<Value> {
    let raw = std::fs::read_to_string(stats_path(user_data)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save(user_data: &Path, stats: &Value) -> Result<(), String> {
    crate::services::common::util::write_json(&stats_path(user_data), stats)
}
