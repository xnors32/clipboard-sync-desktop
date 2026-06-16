use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::error::Result;
use crate::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub config_path: PathBuf,
    pub firebase: FirebaseConfig,
    pub daemon: DaemonConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirebaseConfig {
    pub project_id: String,
    pub api_key: String,
    pub credentials_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    pub polling_interval_ms: u64,
    pub retention_days: u32,
    pub max_clipboard_items: u32,
    pub device_name: String,
    pub clipboard_backend: String,
}

impl Config {
    pub async fn load() -> Result<Self> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| Error::Config("Could not determine config directory".to_string()))?
            .join("clipboard-sync");

        if !config_dir.exists() {
            tokio::fs::create_dir_all(&config_dir).await?;
        }

        let config_file = config_dir.join("config.toml");

        if !config_file.exists() {
            let default = Self::default_config();
            tokio::fs::write(&config_file, &default).await?;
        }

        let config_content = tokio::fs::read_to_string(&config_file).await?;
        let daemon_config: DaemonConfig = toml::from_str(&config_content)
            .map_err(|e| Error::Config(format!("Failed to parse config: {}", e)))?;

        let credentials_path = config_dir.join("firebase-credentials.json");
        if !credentials_path.exists() {
            return Err(Error::Config(
                "Firebase credentials not found. Please set up credentials at ~/.config/clipboard-sync/firebase-credentials.json".to_string()
            ));
        }

        let credentials_json = tokio::fs::read_to_string(&credentials_path).await?;
        let credentials: serde_json::Value = serde_json::from_str(&credentials_json)
            .map_err(|e| Error::Config(format!("Invalid credentials JSON: {}", e)))?;

        let firebase = FirebaseConfig {
            project_id: credentials
                .get("project_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| Error::Config("Missing project_id in credentials".to_string()))?
                .to_string(),
            api_key: credentials
                .get("private_key_id")
                .and_then(|v| v.as_str())
                .unwrap_or("default")
                .to_string(),
            credentials_path: credentials_path.clone(),
        };

        Ok(Config {
            config_path: config_file,
            firebase,
            daemon: daemon_config,
        })
    }

    fn default_config() -> String {
        r#"polling_interval_ms = 500
retention_days = 7
max_clipboard_items = 50
device_name = "my-laptop"
clipboard_backend = "wl-clipboard"
"#.to_string()
    }
}

impl Default for Config {
    fn default() -> Self {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("~/.config"))
            .join("clipboard-sync");

        Self {
            config_path: config_dir.join("config.toml"),
            firebase: FirebaseConfig {
                project_id: String::new(),
                api_key: String::new(),
                credentials_path: config_dir.join("firebase-credentials.json"),
            },
            daemon: DaemonConfig {
                polling_interval_ms: 500,
                retention_days: 7,
                max_clipboard_items: 50,
                device_name: "my-device".to_string(),
                clipboard_backend: "wl-clipboard".to_string(),
            },
        }
    }
}
