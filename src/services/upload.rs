use std::collections::HashMap;

use sqlx::{Postgres, PgPool, Transaction};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::upload::{ImageMetadataRow, ImageUploadResponse, StoredImageBlob},
};

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024; // 5 MB
pub const MAX_UPLOAD_BODY_BYTES: usize = 6 * 1024 * 1024; // 6 MB (allows multipart overhead)

pub struct ParsedUpload {
    pub field_name: String,
    pub filename: String,
    pub data: Vec<u8>,
}

pub struct ParsedMultipartForm {
    pub fields: HashMap<String, String>,
    pub files: Vec<ParsedUpload>,
}

impl ParsedMultipartForm {
    /// Returns the preferred image file (`image` or `file` field), or the first uploaded file.
    pub fn take_image_file(self) -> Option<ParsedUpload> {
        if let Some(pos) = self
            .files
            .iter()
            .position(|f| matches!(f.field_name.as_str(), "image" | "file"))
        {
            let mut files = self.files;
            return Some(files.swap_remove(pos));
        }
        self.files.into_iter().next()
    }
}

/// Detect image MIME type from actual file magic bytes (never trust client headers alone).
/// Explicitly excludes SVG to prevent stored XSS.
pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some("image/png");
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

fn default_extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "bin",
    }
}

fn sanitize_filename(raw: Option<&str>, content_type: &str) -> String {
    let fallback = format!("image.{}", default_extension_for_mime(content_type));
    let Some(name) = raw else {
        return fallback;
    };

    // Strip any directory separators from Windows/Unix paths
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .replace(['\r', '\n', '"'], "");

    if base.is_empty() {
        return fallback;
    }

    base.chars().take(255).collect()
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_boundary(content_type: &str) -> Option<String> {
    for param in content_type.split(';').skip(1) {
        let trimmed = param.trim();
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim().eq_ignore_ascii_case("boundary") {
                let b = value.trim().trim_matches('"').trim();
                if !b.is_empty() && b.len() <= 200 {
                    return Some(b.to_string());
                }
            }
        }
    }
    None
}

fn extract_disposition_param(disposition: &str, param_name: &str) -> Option<String> {
    for part in disposition.split(';').skip(1) {
        let trimmed = part.trim();
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim().eq_ignore_ascii_case(param_name) {
                let cleaned = value.trim().trim_matches('"');
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

/// Parses a `multipart/form-data` request body into text fields and uploaded files.
pub fn parse_multipart_form(
    content_type: &str,
    body: &[u8],
) -> Result<ParsedMultipartForm, AppError> {
    let boundary = extract_boundary(content_type).ok_or_else(|| {
        AppError::BadRequest("Missing boundary in multipart/form-data Content-Type".to_string())
    })?;

    let delimiter = format!("--{boundary}");
    let delim_bytes = delimiter.as_bytes();

    let mut pos = 0usize;
    let mut fields = HashMap::new();
    let mut files = Vec::new();

    while let Some(rel_start) = find_subslice(&body[pos..], delim_bytes) {
        let after_delim = pos + rel_start + delim_bytes.len();

        // Closing boundary "--boundary--"
        if body.get(after_delim..after_delim + 2) == Some(b"--") {
            break;
        }

        // Skip CRLF or LF after opening boundary
        let part_start = if body.get(after_delim..after_delim + 2) == Some(b"\r\n") {
            after_delim + 2
        } else if body.get(after_delim..after_delim + 1) == Some(b"\n") {
            after_delim + 1
        } else {
            return Err(AppError::BadRequest(
                "Malformed multipart/form-data boundary".to_string(),
            ));
        };

        // Locate next boundary to isolate this part
        let Some(next_rel) = find_subslice(&body[part_start..], delim_bytes) else {
            return Err(AppError::BadRequest(
                "Incomplete multipart/form-data payload".to_string(),
            ));
        };
        let mut part_end = part_start + next_rel;

        // Trim the single line ending that precedes the next boundary
        if part_end >= part_start + 2 && &body[part_end - 2..part_end] == b"\r\n" {
            part_end -= 2;
        } else if part_end >= part_start + 1 && body[part_end - 1] == b'\n' {
            part_end -= 1;
        }

        let part = &body[part_start..part_end];

        // Split headers and body
        let (header_bytes, payload) = if let Some(sep) = find_subslice(part, b"\r\n\r\n") {
            (&part[..sep], &part[sep + 4..])
        } else if let Some(sep) = find_subslice(part, b"\n\n") {
            (&part[..sep], &part[sep + 2..])
        } else {
            pos = part_start + next_rel;
            continue;
        };

        let headers_str = std::str::from_utf8(header_bytes).unwrap_or("");
        let mut disposition: Option<&str> = None;
        for line in headers_str.lines() {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-disposition") {
                    disposition = Some(v.trim());
                    break;
                }
            }
        }

        if let Some(disp) = disposition {
            let field_name = extract_disposition_param(disp, "name")
                .unwrap_or_default()
                .to_lowercase();
            let filename = extract_disposition_param(disp, "filename");

            if let Some(fname) = filename {
                if !fname.is_empty() || !payload.is_empty() {
                    files.push(ParsedUpload {
                        field_name,
                        filename: fname,
                        data: payload.to_vec(),
                    });
                }
            } else if !field_name.is_empty() {
                let text = std::str::from_utf8(payload)
                    .map_err(|_| {
                        AppError::BadRequest(format!(
                            "Field '{field_name}' must be valid UTF-8 text"
                        ))
                    })?
                    .to_string();
                fields.insert(field_name, text);
            }
        }

        pos = part_start + next_rel;
    }

    Ok(ParsedMultipartForm { fields, files })
}

/// Parses a `multipart/form-data` request body and extracts the uploaded file.
/// Prefers field name `image` or `file`, otherwise uses the first part with a `filename`.
pub fn parse_multipart_image(content_type: &str, body: &[u8]) -> Result<ParsedUpload, AppError> {
    parse_multipart_form(content_type, body)?
        .take_image_file()
        .ok_or_else(|| {
            AppError::BadRequest(
                "No image file found. Send multipart/form-data with a file field named 'image'"
                    .to_string(),
            )
        })
}

/// Validate image size and magic bytes, returning `(sanitized_filename, content_type, size_bytes)`.
pub fn validate_image_data(
    raw_filename: Option<&str>,
    data: &[u8],
) -> Result<(String, &'static str, i32), AppError> {
    if data.is_empty() {
        return Err(AppError::BadRequest(
            "Uploaded image file is empty".to_string(),
        ));
    }

    if data.len() > MAX_IMAGE_BYTES {
        return Err(AppError::BadRequest(format!(
            "Image exceeds maximum allowed size of {} MB",
            MAX_IMAGE_BYTES / (1024 * 1024)
        )));
    }

    let content_type = detect_image_mime(data).ok_or_else(|| {
        AppError::BadRequest(
            "Unsupported image format. Allowed formats: JPEG, PNG, GIF, WebP".to_string(),
        )
    })?;

    let filename = sanitize_filename(raw_filename, content_type);
    let size_bytes = i32::try_from(data.len())
        .map_err(|_| AppError::BadRequest("Image size is too large".to_string()))?;

    Ok((filename, content_type, size_bytes))
}

/// Insert an image into `product_images` within an existing transaction and return `(image_id, image_url)`.
pub async fn insert_image_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_id: &str,
    raw_filename: Option<&str>,
    data: &[u8],
    base_url: &str,
) -> Result<(String, String), AppError> {
    let (filename, content_type, size_bytes) = validate_image_data(raw_filename, data)?;
    let image_id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO product_images (id, filename, content_type, size_bytes, data, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&image_id)
    .bind(&filename)
    .bind(content_type)
    .bind(size_bytes)
    .bind(data)
    .bind(admin_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::internal_db)?;

    let image_url = format!("{}/uploads/{}", base_url.trim_end_matches('/'), image_id);
    Ok((image_id, image_url))
}

/// Save an uploaded image into MySQL `product_images` table after validating size and magic bytes.
pub async fn save_image_to_db(
    pool: &PgPool,
    admin_id: &str,
    raw_filename: Option<&str>,
    data: Vec<u8>,
    base_url: &str,
) -> Result<ImageUploadResponse, AppError> {
    let (filename, content_type, size_bytes) = validate_image_data(raw_filename, &data)?;
    let image_id = Uuid::new_v4().to_string();

    sqlx::query(
        "INSERT INTO product_images (id, filename, content_type, size_bytes, data, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&image_id)
    .bind(&filename)
    .bind(content_type)
    .bind(size_bytes)
    .bind(&data)
    .bind(admin_id)
    .execute(pool)
    .await
    .map_err(AppError::internal_db)?;

    let row = sqlx::query_as::<_, ImageMetadataRow>(
        "SELECT id, filename, content_type, size_bytes, uploaded_by, created_at
         FROM product_images
         WHERE id = $1",
    )
    .bind(&image_id)
    .fetch_one(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(row.into_response(base_url))
}

pub async fn get_image_blob(pool: &PgPool, image_id: &str) -> Result<StoredImageBlob, AppError> {
    sqlx::query_as::<_, StoredImageBlob>(
        "SELECT content_type, data
         FROM product_images
         WHERE id = $1",
    )
    .bind(image_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::internal_db)?
    .ok_or_else(|| AppError::NotFound("Image not found".to_string()))
}

pub async fn list_images(
    pool: &PgPool,
    base_url: &str,
) -> Result<Vec<ImageUploadResponse>, AppError> {
    let rows = sqlx::query_as::<_, ImageMetadataRow>(
        "SELECT id, filename, content_type, size_bytes, uploaded_by, created_at
         FROM product_images
         ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::internal_db)?;

    Ok(rows
        .into_iter()
        .map(|row| row.into_response(base_url))
        .collect())
}

pub async fn delete_image(pool: &PgPool, image_id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM product_images WHERE id = $1")
        .bind(image_id)
        .execute(pool)
        .await
        .map_err(AppError::internal_db)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Image not found".to_string()));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
    ];

    #[test]
    fn detects_supported_image_formats_and_rejects_svg() {
        assert_eq!(detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(detect_image_mime(SAMPLE_PNG), Some("image/png"));
        assert_eq!(detect_image_mime(b"GIF89a1234"), Some("image/gif"));
        assert_eq!(detect_image_mime(b"RIFF\x00\x00\x00\x00WEBP"), Some("image/webp"));
        assert_eq!(detect_image_mime(b"<svg xmlns='http://www.w3.org/2000/svg'>"), None);
        assert_eq!(detect_image_mime(b"hello world"), None);
    }

    #[test]
    fn parses_multipart_form_data_preserving_binary_bytes() {
        let boundary = "----TestBoundary123";
        let content_type = format!("multipart/form-data; boundary={boundary}");

        let mut body = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"title\"\r\n\r\nignored\r\n",
        );
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"image\"; filename=\"C:\\pics\\shoe.png\"\r\nContent-Type: image/png\r\n\r\n",
        );
        body.extend_from_slice(SAMPLE_PNG);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let parsed = parse_multipart_image(&content_type, &body).unwrap();
        assert_eq!(parsed.data, SAMPLE_PNG);
        assert_eq!(sanitize_filename(Some(&parsed.filename), "image/png"), "shoe.png");
    }

    #[test]
    fn rejects_multipart_without_file() {
        let boundary = "abc";
        let content_type = "multipart/form-data; boundary=\"abc\"";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nhi\r\n--{boundary}--\r\n"
        );
        assert!(parse_multipart_image(content_type, body.as_bytes()).is_err());
    }
}
