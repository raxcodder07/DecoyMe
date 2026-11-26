use serde_json::json;
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

use super::AppConfig;
use crate::monitor::Calibration;

const STORE: &str = "settings.json";
const KEY: &str = "decoyme.api-key";
const SERVICE: &str = "DecoyMe";
const LEGACY_CALIBRATION: &str = "screen-calibration";

pub fn load(app: &AppHandle) -> Result<Option<AppConfig>, String> {
    let store = app.store(STORE).map_err(|e| e.to_string())?;
    let Some(value) = store.get("config") else {
        return Ok(None);
    };
    let mut config: AppConfig = serde_json::from_value(value).map_err(|e| e.to_string())?;
    config.api_key = keyring::Entry::new(SERVICE, KEY)
        .map_err(|e| e.to_string())?
        .get_password()
        .unwrap_or_default();
    if config.validate().is_err() {
        return Ok(None);
    }
    Ok(Some(config))
}

pub fn save(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    config.validate()?;
    let entry = keyring::Entry::new(SERVICE, KEY).map_err(|e| e.to_string())?;
    if config.provider.eq_ignore_ascii_case("ollama") || config.api_key.is_empty() {
        let _ = entry.delete_credential();
    } else {
        entry
            .set_password(&config.api_key)
            .map_err(|e| format!("Could not save API key to the operating-system keychain: {e}"))?;
    }
    let store = app.store(STORE).map_err(|e| e.to_string())?;
    let mut safe = config.clone();
    safe.api_key.clear();
    store.set("config", json!(safe));
    store.save().map_err(|e| e.to_string())
}

pub fn load_calibration(app: &AppHandle, monitor_id: u32) -> Result<Option<Calibration>, String> {
    let store = app.store(STORE).map_err(|e| e.to_string())?;
    let key = format!("screen-calibration-{monitor_id}");
    if let Some(value) = store.get(key) {
        return serde_json::from_value(value)
            .map(Some)
            .map_err(|e| format!("Could not read screen calibration: {e}"));
    }
    let Some(value) = store.get(LEGACY_CALIBRATION) else {
        return Ok(None);
    };
    let legacy: Calibration = serde_json::from_value(value)
        .map_err(|e| format!("Could not read screen calibration: {e}"))?;
    Ok((legacy.monitor_id == monitor_id).then_some(legacy))
}

pub fn save_calibration(app: &AppHandle, calibration: &Calibration) -> Result<(), String> {
    crate::monitor::validate(
        calibration,
        calibration.screen_width,
        calibration.screen_height,
    )?;
    let store = app.store(STORE).map_err(|e| e.to_string())?;
    store.set(
        format!("screen-calibration-{}", calibration.monitor_id),
        json!(calibration),
    );
    store.save().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serialization_never_needs_to_contain_the_secret() {
        let mut c = AppConfig {
            provider: "Ollama".into(),
            model: "llava".into(),
            endpoint: "http://localhost:11434/v1".into(),
            api_key: "".into(),
            language: "English".into(),
            persona: "short".into(),
            context: String::new(),
            reply_length: "Short".into(),
            typing_delay_ms: 2200,
            auto_send: false,
            monitor_id: None,
        };
        c.api_key.clear();
        let value = serde_json::to_value(c).unwrap();
        assert_eq!(value["apiKey"], "");
        assert!(!value.to_string().contains("secret"));
    }
}
