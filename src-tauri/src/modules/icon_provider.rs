use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows_icons::{get_icon_base64_by_path_with_size, IconSize};

static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> =
    OnceLock::new();

pub fn get_icon_data(path: &str) -> Option<String> {
    let path = path.trim();

    if path.is_empty() {
        return None;
    }

    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let cache_key = path.to_lowercase();

    if let Ok(cache_guard) = cache.lock() {
        if let Some(cached_icon) = cache_guard.get(&cache_key) {
            return cached_icon.clone();
        }
    }

    let icon = get_icon_base64_by_path_with_size(
        path,
        IconSize::Large,
    )
    .ok()
    .map(|base64| format!("data:image/png;base64,{base64}"));

    if let Ok(mut cache_guard) = cache.lock() {
        cache_guard.insert(cache_key, icon.clone());
    }

    icon
}
