use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    #[serde(default, alias = "api_key")]
    pub api_key: String,
    pub language: String,
    pub persona: String,
    #[serde(default)]
    pub context: String,
    #[serde(default = "default_reply_length")]
    pub reply_length: String,
    #[serde(default = "default_typing_delay")]
    pub typing_delay_ms: u64,
    #[serde(default)]
    pub auto_send: bool,
    #[serde(default)]
    pub monitor_id: Option<u32>,
}

fn default_reply_length() -> String {
    "Short".into()
}

fn default_typing_delay() -> u64 {
    2200
}

impl AppConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("Choose a model.".into());
        }
        let url = self.endpoint.trim();
        if !(url.starts_with("https://")
            || url.starts_with("http://localhost")
            || url.starts_with("http://127.0.0.1"))
        {
            return Err("Endpoint must use HTTPS, or localhost for a local model.".into());
        }
        if !self.provider.eq_ignore_ascii_case("ollama") && self.api_key.trim().is_empty() {
            return Err("Enter an API key for this provider.".into());
        }
        if self.persona.len() > 2000 {
            return Err("Personality instructions must be under 2,000 characters.".into());
        }
        if self.context.chars().count() > 2000 {
            return Err("Chat context must be under 2,000 characters.".into());
        }
        if !matches!(self.reply_length.as_str(), "Short" | "Medium") {
            return Err("Reply length must be Short or Medium.".into());
        }
        if self.typing_delay_ms < 1500 || self.typing_delay_ms > 3000 {
            return Err("Reply delay must be between 1,500 and 3,000 milliseconds.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> AppConfig {
        AppConfig {
            provider: "OpenAI".into(),
            model: "vision-model".into(),
            endpoint: "https://api.example.com/v1".into(),
            api_key: "test".into(),
            language: "English".into(),
            persona: "Brief".into(),
            context: String::new(),
            reply_length: "Short".into(),
            typing_delay_ms: 2200,
            auto_send: false,
            monitor_id: None,
        }
    }
    #[test]
    fn accepts_secure_remote_and_local_endpoints() {
        assert!(sample().validate().is_ok());
        let mut c = sample();
        c.endpoint = "http://localhost:11434/v1".into();
        assert!(c.validate().is_ok());
    }
    #[test]
    fn rejects_insecure_remote_endpoint() {
        let mut c = sample();
        c.endpoint = "http://example.com".into();
        assert!(c.validate().is_err());
    }
    #[test]
    fn requires_key_for_cloud_provider() {
        let mut c = sample();
        c.api_key.clear();
        assert!(c.validate().is_err());
    }

    #[test]
    fn reads_frontend_camel_case_api_key() {
        let value = serde_json::json!({
            "provider": "OpenAI",
            "model": "vision-model",
            "endpoint": "https://api.example.com/v1",
            "apiKey": "secret-from-frontend",
            "language": "English",
            "persona": "Brief"
        });
        let config: AppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.api_key, "secret-from-frontend");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn reads_legacy_snake_case_stored_api_key() {
        let value = serde_json::json!({
            "provider": "OpenAI",
            "model": "vision-model",
            "endpoint": "https://api.example.com/v1",
            "api_key": "",
            "language": "English",
            "persona": "Brief"
        });
        let config: AppConfig = serde_json::from_value(value).unwrap();
        assert!(config.api_key.is_empty());
    }
}
mod store;
pub use store::{load, load_calibration, save, save_calibration};
