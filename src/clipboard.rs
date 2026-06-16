use crate::{config::Config, models::{ClipboardChange, ClipboardItemType}, error::Result, Error};
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;
use tracing::{debug, error};

pub struct ClipboardMonitor {
    last_hash: u64,
    config: Config,
}

impl ClipboardMonitor {
    pub fn new(config: &Config) -> Self {
        Self {
            last_hash: 0,
            config: config.clone(),
        }
    }

    pub async fn check_for_changes(&mut self) -> Result<Option<ClipboardChange>> {
        match self.get_clipboard_content().await {
            Ok(content) => {
                let current_hash = Self::calculate_hash(&content);
                
                if current_hash != self.last_hash {
                    self.last_hash = current_hash;
                    debug!("Clipboard change detected");
                    
                    Ok(Some(ClipboardChange {
                        content,
                        item_type: ClipboardItemType::Text,
                        timestamp: chrono::Utc::now().timestamp(),
                    }))
                } else {
                    Ok(None)
                }
            }
            Err(e) => {
                error!("Failed to get clipboard content: {}", e);
                Err(e)
            }
        }
    }

    async fn get_clipboard_content(&self) -> Result<String> {
        match self.config.daemon.clipboard_backend.as_str() {
            "wl-clipboard" => self.get_from_wl_clipboard().await,
            "x11" => self.get_from_x11_clipboard().await,
            "cliphist" => self.get_from_cliphist().await,
            _ => self.get_from_wl_clipboard().await, // default
        }
    }

    async fn get_from_wl_clipboard(&self) -> Result<String> {
        let output = tokio::process::Command::new("wl-paste")
            .output()
            .await
            .map_err(|e| Error::Clipboard(format!("wl-paste failed: {}", e)))?;

        String::from_utf8(output.stdout)
            .map_err(|e| Error::Clipboard(format!("Invalid UTF-8: {}", e)))
    }

    async fn get_from_x11_clipboard(&self) -> Result<String> {
        let output = tokio::process::Command::new("xclip")
            .args(&["-selection", "clipboard", "-o"])
            .output()
            .await
            .map_err(|e| Error::Clipboard(format!("xclip failed: {}", e)))?;

        String::from_utf8(output.stdout)
            .map_err(|e| Error::Clipboard(format!("Invalid UTF-8: {}", e)))
    }

    async fn get_from_cliphist(&self) -> Result<String> {
        let list_output = tokio::process::Command::new("cliphist")
            .arg("list")
            .output()
            .await
            .map_err(|e| Error::Clipboard(format!("cliphist list failed: {}", e)))?;

        let list = String::from_utf8(list_output.stdout)
            .map_err(|e| Error::Clipboard(format!("Invalid UTF-8: {}", e)))?;

        let latest = list.lines().next()
            .ok_or_else(|| Error::Clipboard("cliphist list is empty".to_string()))?;

        let mut child = tokio::process::Command::new("cliphist")
            .arg("decode")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| Error::Clipboard(format!("cliphist decode failed: {}", e)))?;

        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(latest.as_bytes()).await?;
        }

        let output = child.wait_with_output().await
            .map_err(|e| Error::Clipboard(format!("cliphist decode output failed: {}", e)))?;

        String::from_utf8(output.stdout)
            .map_err(|e| Error::Clipboard(format!("Invalid UTF-8: {}", e)))
    }

    fn calculate_hash(content: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        hasher.finish()
    }

    pub async fn set_clipboard_from_item(&self, content: &str) -> Result<()> {
        match self.config.daemon.clipboard_backend.as_str() {
            "wl-clipboard" => self.set_to_wl_clipboard(content).await,
            "x11" => self.set_to_x11_clipboard(content).await,
            _ => self.set_to_wl_clipboard(content).await,
        }
    }

    async fn set_to_wl_clipboard(&self, content: &str) -> Result<()> {
        use tokio::io::AsyncWriteExt;
        
        let mut child = tokio::process::Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| Error::Clipboard(format!("wl-copy failed: {}", e)))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(content.as_bytes()).await?;
        }

        Ok(())
    }

    async fn set_to_x11_clipboard(&self, content: &str) -> Result<()> {
        use tokio::io::AsyncWriteExt;
        
        let mut child = tokio::process::Command::new("xclip")
            .args(&["-selection", "clipboard", "-i"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| Error::Clipboard(format!("xclip failed: {}", e)))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(content.as_bytes()).await?;
        }

        Ok(())
    }
}
