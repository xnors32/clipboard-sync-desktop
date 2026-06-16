use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardItemType {
    Text,
    Image,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: String,
    pub user_id: String,
    pub content: String, // text content or base64 for image/file
    pub item_type: ClipboardItemType,
    pub timestamp: i64,
    pub device_source: String, // "laptop", "phone", etc
    pub file_url: Option<String>, // For cloud storage URL if file
    pub file_name: Option<String>,
    pub file_size: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardChange {
    pub content: String,
    pub item_type: ClipboardItemType,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirestoreClipboardItem {
    #[serde(skip)]
    pub id: String,
    pub content: String,
    #[serde(rename = "type")]
    pub item_type: ClipboardItemType,
    pub timestamp: i64,
    pub device_source: String,
    pub file_url: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<i64>,
}

impl From<ClipboardItem> for FirestoreClipboardItem {
    fn from(item: ClipboardItem) -> Self {
        Self {
            id: item.id,
            content: item.content,
            item_type: item.item_type,
            timestamp: item.timestamp,
            device_source: item.device_source,
            file_url: item.file_url,
            file_name: item.file_name,
            file_size: item.file_size,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
    pub user_id: String,
}
