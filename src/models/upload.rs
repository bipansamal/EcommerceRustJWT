use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct ImageMetadataRow {
    pub id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u32,
    pub uploaded_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ImageUploadResponse {
    pub id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u32,
    pub image_url: String,
    pub uploaded_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl ImageMetadataRow {
    pub fn into_response(self, base_url: &str) -> ImageUploadResponse {
        let image_url = format!("{}/uploads/{}", base_url.trim_end_matches('/'), self.id);
        ImageUploadResponse {
            id: self.id,
            filename: self.filename,
            content_type: self.content_type,
            size_bytes: self.size_bytes,
            image_url,
            uploaded_by: self.uploaded_by,
            created_at: self.created_at,
        }
    }
}

#[derive(Debug, FromRow)]
pub struct StoredImageBlob {
    pub content_type: String,
    pub data: Vec<u8>,
}
