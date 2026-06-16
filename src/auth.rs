use crate::{config::Config, models::AuthToken, error::Result, Error};
use std::path::PathBuf;
use tracing::{info, debug};

pub struct AuthManager {
    token: Option<AuthToken>,
    token_path: PathBuf,
}

impl AuthManager {
    pub async fn new(_config: &Config) -> Result<Self> {
        let token_path = dirs::config_dir()
            .ok_or_else(|| Error::Auth("Could not determine config directory".to_string()))?
            .join("clipboard-sync")
            .join("auth-token.json");

        let token = Self::load_token(&token_path).await.ok();

        Ok(Self {
            token,
            token_path,
        })
    }

    pub async fn is_authenticated(&self) -> Result<bool> {
        if let Some(token) = &self.token {
            // Check if token is still valid (not expired)
            let now = chrono::Utc::now().timestamp();
            Ok(token.expires_at > now)
        } else {
            Ok(false)
        }
    }

    pub async fn authenticate(&mut self) -> Result<()> {
        info!("Creating local development token...");
        self.token = Some(AuthToken {
            access_token: "dev-token".to_string(),
            refresh_token: None,
            expires_at: chrono::Utc::now().timestamp() + 365 * 24 * 3600,
            user_id: "dev-user".to_string(),
        });
        self.save_token().await?;
        info!("Development token created at {}", self.token_path.display());
        Ok(())
    }

    pub fn get_token(&self) -> Result<&AuthToken> {
        self.token
            .as_ref()
            .ok_or_else(|| Error::Auth("Not authenticated".to_string()))
    }

    async fn load_token(path: &PathBuf) -> Result<AuthToken> {
        let content = tokio::fs::read_to_string(path).await?;
        let token: AuthToken = serde_json::from_str(&content)?;
        Ok(token)
    }

    async fn save_token(&self) -> Result<()> {
        if let Some(token) = &self.token {
            let json = serde_json::to_string_pretty(&token)?;
            tokio::fs::write(&self.token_path, json).await?;
            debug!("Token saved to {}", self.token_path.display());
        }
        Ok(())
    }
}
