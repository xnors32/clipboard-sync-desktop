use crate::{
    config::Config,
    models::ClipboardChange,
    auth::AuthManager,
    error::Result,
    Error,
};
use tracing::{debug, info};
use chrono::Duration;

const FIRESTORE_BASE: &str = "https://firestore.googleapis.com/v1";

pub struct FirebaseClient {
    user_id: String,
    project_id: String,
    api_key: String,
    device_name: String,
    retention_days: u32,
    client: reqwest::Client,
}

impl FirebaseClient {
    pub async fn new(config: &Config, auth: &AuthManager) -> Result<Self> {
        let user_id = auth.get_token()?.user_id.clone();
        info!("Firebase client initialized for user: {}", user_id);
        Ok(Self {
            user_id,
            project_id: config.firebase.project_id.clone(),
            api_key: config.firebase.api_key.clone(),
            device_name: config.daemon.device_name.clone(),
            retention_days: config.daemon.retention_days,
            client: reqwest::Client::new(),
        })
    }

    fn items_path(&self) -> String {
        format!(
            "{}/projects/{}/databases/(default)/documents/users/{}/clipboard/items",
            FIRESTORE_BASE, self.project_id, self.user_id
        )
    }

    pub async fn upload_clipboard_item(&self, change: &ClipboardChange) -> Result<()> {
        debug!("Uploading clipboard item to Firestore");

        let url = self.items_path();

        let doc = serde_json::json!({
            "fields": {
                "content":    { "stringValue": change.content },
                "type":       { "stringValue": "text" },
                "timestamp":  { "integerValue": change.timestamp.to_string() },
                "deviceSource": { "stringValue": self.device_name },
            }
        });

        let resp = self.client
            .post(&url)
            .query(&[("key", self.api_key.as_str())])
            .json(&doc)
            .send()
            .await
            .map_err(|e| Error::Firebase(format!("upload failed: {}", e)))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Error::Firebase(format!("upload error: {}", body)));
        }

        info!("Clipboard item uploaded");
        Ok(())
    }

    pub async fn sync_from_cloud(&self) -> Result<Option<String>> {
        debug!("Syncing from cloud...");

        let url = self.items_path();

        let resp = self.client
            .get(&url)
            .query(&[
                ("key", self.api_key.as_str()),
                ("orderBy", "timestamp"),
                ("pageSize", "1"),
            ])
            .send()
            .await
            .map_err(|e| Error::Firebase(format!("sync failed: {}", e)))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Error::Firebase(format!("sync error: {}", body)));
        }

        let body: serde_json::Value = resp.json().await
            .map_err(|e| Error::Firebase(format!("sync parse error: {}", e)))?;

        if let Some(docs) = body.get("documents").and_then(|d| d.as_array()) {
            if let Some(doc) = docs.first() {
                let content = doc
                    .pointer("/fields/content/stringValue")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                return Ok(Some(content.to_string()));
            }
        }

        Ok(None)
    }

    pub async fn cleanup_old_items(&self) -> Result<usize> {
        let cutoff = chrono::Utc::now()
            .checked_sub_signed(Duration::days(self.retention_days as i64))
            .ok_or_else(|| Error::Firebase("Date calculation failed".to_string()))?
            .timestamp();

        info!("Running cleanup for items older than {} days", self.retention_days);

        let url = self.items_path();

        let resp = self.client
            .get(&url)
            .query(&[("key", self.api_key.as_str())])
            .send()
            .await
            .map_err(|e| Error::Firebase(format!("cleanup query failed: {}", e)))?;

        if !resp.status().is_success() {
            return Ok(0);
        }

        let body: serde_json::Value = resp.json().await
            .map_err(|e| Error::Firebase(format!("cleanup parse error: {}", e)))?;

        let mut deleted = 0usize;
        if let Some(docs) = body.get("documents").and_then(|d| d.as_array()) {
            for doc in docs {
                let ts = doc
                    .pointer("/fields/timestamp/integerValue")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(0);
                if ts < cutoff {
                    let name = doc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if !name.is_empty() {
                        let del_resp = self.client
                            .delete(name)
                            .query(&[("key", self.api_key.as_str())])
                            .send()
                            .await;
                        if let Ok(r) = del_resp {
                            if r.status().is_success() {
                                deleted += 1;
                            }
                        }
                    }
                }
            }
        }

        info!("Cleanup completed. Deleted {} items", deleted);
        Ok(deleted)
    }
}
