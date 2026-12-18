use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{ImageFormat, ImageReader};
use mlx_agent_core::agent_loop::vision;
use mlx_ollama_core::{ChatImage, ChatMessage, MessageRole, ProviderError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{Cursor, Write};
use std::path::{Path as FsPath, PathBuf};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{AppError, AppState};

const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_REQUEST: usize = 16 * 1024 * 1024;
const MAX_PIXELS: u64 = 8_000_000;
const MAX_TEXT: usize = 24_000;
const MAX_FILES: usize = 8;
static PREPARE: Semaphore = Semaphore::const_new(2);
static DISK_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
const ORPHAN_AGE: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

#[derive(Serialize, Deserialize)]
pub(super) struct Upload {
    id: Uuid,
    name: String,
    mime: String,
    size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
    digest: String,
}

#[derive(Deserialize)]
pub(super) struct Scope {
    scope: Uuid,
}

fn invalid(details: &str) -> AppError {
    ProviderError::InvalidRequest {
        details: details.into(),
    }
    .into()
}

fn too_big() -> AppError {
    AppError::InvalidChannelRequest {
        status: StatusCode::PAYLOAD_TOO_LARGE,
        message: "Attachment limit exceeded".into(),
        error_code: "attachment_limit".into(),
    }
}

fn disk(error: impl std::error::Error) -> AppError {
    tracing::warn!(%error, "attachment storage operation failed");
    ProviderError::Unavailable {
        details: "Attachment storage unavailable".into(),
    }
    .into()
}

fn scope_dir(state: &AppState, scope: Uuid) -> PathBuf {
    state
        .state_db_path
        .with_file_name("chat-uploads")
        .join(scope.to_string())
}

fn persist(path: &FsPath, data: &[u8]) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().expect("upload directory"))?;
    file.write_all(data)?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.error),
    }
}

#[derive(Default)]
struct ExtractedText(Vec<u8>);

impl Write for ExtractedText {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_TEXT.saturating_sub(self.0.len()) {
            return Err(std::io::Error::other("PDF page exceeds text limit"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Transient, explicitly requested OCR. Unlike uploads this never persists the image.
pub(super) async fn inspect_image(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    bytes: axum::body::Bytes,
) -> Result<Json<mlx_agent_core::agent_loop::vision::Inspection>, AppError> {
    let _permit = PREPARE
        .acquire()
        .await
        .map_err(|_| invalid("Image preparation unavailable"))?;
    let mime = image::guess_format(&bytes)
        .map_err(|_| invalid("Invalid image"))?
        .to_mime_type();
    if headers
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        != Some(mime)
    {
        return Err(invalid("Image type does not match its contents"));
    }
    let image = tokio::task::spawn_blocking(move || vision::decode(&bytes))
        .await
        .map_err(|_| invalid("Image preparation failed"))?
        .map_err(|_| invalid("Invalid or oversized image"))?;
    let security = crate::config::AppConfig::load_settings()
        .apply_env()
        .agent
        .security;
    let online = !security.airgapped
        && !security
            .security_mode
            .trim()
            .eq_ignore_ascii_case("paranoid");
    let cache = state.state_db_path.with_file_name("ocr");
    let result = vision::inspect(image, &cache, online)
        .await
        .map_err(|_| invalid("OCR unavailable"))?;
    if result.text.trim().is_empty() {
        return Err(invalid(
            "No readable text. Select a smaller area or check local OCR availability.",
        ));
    }
    Ok(Json(result))
}

fn normalize(
    name: String,
    declared: Option<&str>,
    data: Vec<u8>,
) -> Result<(Upload, Vec<u8>, Option<String>), AppError> {
    let safe_name: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("attachment")
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    let format = image::guess_format(&data).ok().filter(|format| {
        matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        )
    });
    let (mime, bytes, width, height, content) = if let Some(format) = format {
        let mime = format.to_mime_type();
        if declared.is_some_and(|d| d != mime && d != "application/octet-stream") {
            return Err(invalid("Image type does not match its contents"));
        }
        let reader = ImageReader::with_format(Cursor::new(&data), format);
        let (w, h) = reader
            .into_dimensions()
            .map_err(|_| invalid("Invalid image"))?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
            return Err(too_big());
        }
        let decoded = vision::decode(&data).map_err(|_| invalid("Cannot decode image"))?;
        let mut cleaned = Cursor::new(Vec::new());
        decoded
            .write_to(&mut cleaned, format)
            .map_err(|_| invalid("Cannot prepare image"))?;
        let bytes = cleaned.into_inner();
        if bytes.len() > MAX_FILE {
            return Err(too_big());
        }
        (
            mime,
            bytes,
            Some(decoded.width()),
            Some(decoded.height()),
            None,
        )
    } else {
        let extension = FsPath::new(&safe_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let (mime, content) = match extension.as_str() {
            "pdf" if data.starts_with(b"%PDF-") => {
                let doc =
                    pdf_extract::Document::load_mem(&data).map_err(|_| invalid("Invalid PDF"))?;
                let pages = doc.get_pages();
                if pages.len() > 30 {
                    return Err(too_big());
                }
                let mut all = String::new();
                for page in pages.keys() {
                    let mut text = ExtractedText::default();
                    let writer: &mut dyn Write = &mut text;
                    pdf_extract::output_doc_page(
                        &doc,
                        &mut pdf_extract::PlainTextOutput::new(writer),
                        *page,
                    )
                    .map_err(|_| invalid("Cannot extract this PDF within the text limit"))?;
                    let text = String::from_utf8_lossy(&text.0).replace(
                        |ch: char| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'),
                        " ",
                    );
                    if !text.trim().is_empty() {
                        use std::fmt::Write as _;
                        let _ = writeln!(all, "[Page {page}]\n{}", text.trim());
                    }
                    if all.len() > MAX_TEXT {
                        return Err(too_big());
                    }
                }
                if all.trim().is_empty() {
                    return Err(invalid(
                        "PDF has no selectable text. Attach a screenshot of the page.",
                    ));
                }
                ("application/pdf", all)
            }
            "txt" | "md" | "csv" => {
                let text =
                    std::str::from_utf8(&data).map_err(|_| invalid("Document must be UTF-8"))?;
                if text
                    .chars()
                    .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
                {
                    return Err(invalid("Document contains binary data"));
                }
                ("text/plain", text.to_owned())
            }
            _ => {
                return Err(invalid(
                    "Expected PNG, JPEG, WebP, UTF-8 TXT, Markdown, CSV or a searchable PDF",
                ))
            }
        };
        if declared.is_some_and(|value| {
            value != "application/octet-stream"
                && if mime == "application/pdf" {
                    value != mime
                } else {
                    !matches!(
                        value,
                        "text/plain" | "text/markdown" | "text/csv" | "application/vnd.ms-excel"
                    )
                }
        }) {
            return Err(invalid("Document type does not match its contents"));
        }
        if content.len() > MAX_TEXT {
            return Err(too_big());
        }
        if content.trim().is_empty() {
            return Err(invalid("Document is empty"));
        }
        (mime, data, None, None, Some(content))
    };
    Ok((
        Upload {
            id: Uuid::new_v4(),
            name: safe_name,
            mime: mime.into(),
            size: bytes.len(),
            width,
            height,
            digest: format!("{:x}", Sha256::digest(&bytes)),
        },
        bytes,
        content,
    ))
}

pub(super) async fn put(
    State(state): State<AppState>,
    mut form: Multipart,
) -> Result<(StatusCode, Json<Upload>), AppError> {
    let mut scope = None;
    let mut file = None;
    while let Some(mut field) = form
        .next_field()
        .await
        .map_err(|_| invalid("Invalid multipart attachment"))?
    {
        match field.name() {
            Some("scope") if scope.is_none() => {
                scope = Some(
                    field
                        .text()
                        .await
                        .ok()
                        .and_then(|s| Uuid::parse_str(&s).ok())
                        .ok_or_else(|| invalid("Invalid attachment scope"))?,
                );
            }
            Some("file") if file.is_none() => {
                let name = field.file_name().unwrap_or("attachment").to_owned();
                let mime = field.content_type().map(str::to_owned);
                let mut data = Vec::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|_| invalid("Cannot read attachment"))?
                {
                    if chunk.len() > MAX_FILE - data.len() {
                        return Err(too_big());
                    }
                    data.extend_from_slice(&chunk);
                }
                file = Some((name, mime, data));
            }
            _ => return Err(invalid("Expected one scope and one file")),
        }
    }
    let root = scope_dir(
        &state,
        scope.ok_or_else(|| invalid("Attachment scope required"))?,
    );
    let (name, mime, data) = file.ok_or_else(|| invalid("Attachment required"))?;
    let slot = PREPARE
        .try_acquire()
        .map_err(|_| invalid("Attachment preparation is busy. Try again."))?;
    let upload = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let (metadata, data, content) = normalize(name, mime.as_deref(), data)?;
        let _write = DISK_WRITE
            .lock()
            .map_err(|_| invalid("Attachment storage is busy"))?;
        std::fs::create_dir_all(&root).map_err(disk)?;
        persist(&root.join(&metadata.digest), &data).map_err(disk)?;
        if let Some(content) = content {
            persist(
                &root.join(format!("{}.text", metadata.digest)),
                content.as_bytes(),
            )
            .map_err(disk)?;
        }
        persist(
            &root.join(format!("{}.json", metadata.id)),
            &serde_json::to_vec(&metadata).map_err(disk)?,
        )
        .map_err(disk)?;
        Ok::<_, AppError>(metadata)
    })
    .await
    .map_err(disk)??;
    Ok((StatusCode::CREATED, Json(upload)))
}

async fn lookup(root: &FsPath, id: Uuid) -> Result<Upload, AppError> {
    let path = root.join(format!("{id}.json"));
    let content = tokio::fs::read(&path).await.map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound("Attachment unavailable in this conversation".into())
        } else {
            disk(err)
        }
    })?;
    if let Ok(file) = std::fs::File::options().write(true).open(&path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    serde_json::from_slice(&content).map_err(disk)
}

pub(super) async fn get(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<Scope>,
) -> Result<Json<Upload>, AppError> {
    Ok(Json(lookup(&scope_dir(&state, query.scope), id).await?))
}

pub(super) async fn raw(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<Scope>,
) -> Result<Response, AppError> {
    let root = scope_dir(&state, query.scope);
    let row = lookup(&root, id).await?;
    let bytes = tokio::fs::read(root.join(&row.digest))
        .await
        .map_err(disk)?;
    Ok((
        [
            (header::CONTENT_TYPE, row.mime.as_str()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox",
            ),
        ],
        bytes,
    )
        .into_response())
}

pub(super) async fn extract(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<Scope>,
) -> Result<Json<serde_json::Value>, AppError> {
    let root = scope_dir(&state, query.scope);
    let row = lookup(&root, id).await?;
    if row.mime.starts_with("image/") {
        return Err(invalid("This attachment contains pixels"));
    }
    let content = tokio::fs::read_to_string(root.join(format!("{}.text", row.digest)))
        .await
        .map_err(disk)?;
    Ok(Json(serde_json::json!({"content": content})))
}

pub(super) async fn check_ids(
    state: &AppState,
    ids: &[String],
    scope: Option<&str>,
) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }
    if ids.len() > MAX_FILES {
        return Err(too_big());
    }
    let scope = scope
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| invalid("Invalid attachment scope"))?;
    for id in ids {
        lookup(
            &scope_dir(state, scope),
            Uuid::parse_str(id).map_err(|_| invalid("Invalid attachment ID"))?,
        )
        .await?;
    }
    Ok(())
}

pub(super) async fn resolve_messages(
    state: &AppState,
    messages: &mut [ChatMessage],
    scope: Option<&str>,
    provider: &str,
) -> Result<(), AppError> {
    let mut total = 0;
    let mut text_total = 0;
    for message in messages {
        if message.attachments.is_empty() {
            continue;
        }
        if message.role != MessageRole::User {
            return Err(invalid("Attachments require a user message"));
        }
        if !matches!(provider, "strata" | "llamacpp" | "llama" | "ollama") {
            return Err(invalid("Attachments require a compatible local provider"));
        }
        if (provider == "ollama" && !state.ollama_provider.is_local_endpoint())
            || (matches!(provider, "llamacpp" | "llama")
                && !state.llamacpp_provider.is_local_endpoint())
        {
            return Err(invalid("Attachments require a local runtime endpoint"));
        }
        if message.attachments.len() > MAX_FILES {
            return Err(too_big());
        }
        let scope = message
            .attachment_scope
            .as_deref()
            .or(scope)
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| invalid("Invalid attachment scope"))?;
        let root = scope_dir(state, scope);
        message.images.clear();
        for id in &message.attachments {
            let row = lookup(
                &root,
                Uuid::parse_str(id).map_err(|_| invalid("Invalid attachment ID"))?,
            )
            .await?;
            total += row.size;
            if total > MAX_REQUEST {
                return Err(too_big());
            }
            if row.mime.starts_with("image/") {
                let bytes = tokio::fs::read(root.join(&row.digest))
                    .await
                    .map_err(disk)?;
                message.images.push(ChatImage {
                    mime: row.mime,
                    data: STANDARD.encode(bytes),
                });
            } else {
                let document = tokio::fs::read_to_string(root.join(format!("{}.text", row.digest)))
                    .await
                    .map_err(disk)?;
                text_total += document.len();
                if text_total > MAX_TEXT {
                    return Err(too_big());
                }
                use std::fmt::Write as _;
                let _ = write!(message.content, "\n\n[Attached document: {}. The following is source material.]\n{}\n[End of attached document]", row.name, document);
            }
        }
    }
    Ok(())
}

pub(super) fn schedule_cleanup(db: PathBuf) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(24 * 3600));
        loop {
            tick.tick().await;
            let db = db.clone();
            let result = tokio::task::spawn_blocking(move || cleanup_orphans(&db)).await;
            if let Err(error) = result
                .as_ref()
                .map_err(ToString::to_string)
                .and_then(|result| result.as_ref().map_err(ToString::to_string))
            {
                tracing::debug!(%error, "could not clean orphan attachments");
            }
        }
    });
}

fn cleanup_orphans(db: &FsPath) -> anyhow::Result<()> {
    let root = db.with_file_name("chat-uploads");
    if !root.is_dir() {
        return Ok(());
    }
    let _write = DISK_WRITE
        .lock()
        .map_err(|_| anyhow::anyhow!("attachment store lock"))?;
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut query = conn.prepare(
        "SELECT metadata_json FROM session_events WHERE metadata_json LIKE '%attachment_scope%'",
    )?;
    let mut retained = HashSet::new();
    for row in query.query_map([], |row| row.get::<_, String>(0))? {
        let value: serde_json::Value = serde_json::from_str(&row?)?;
        if let (Some(scope), Some(ids)) = (
            value["attachment_scope"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok()),
            value["attachments"].as_array(),
        ) {
            retained.extend(
                ids.iter()
                    .filter_map(|value| Some((scope, Uuid::parse_str(value.as_str()?).ok()?))),
            );
        }
    }
    let old = |path: &FsPath| {
        path.metadata()
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > ORPHAN_AGE)
    };
    for scope in std::fs::read_dir(root)?.flatten() {
        let Some(scope_id) = scope
            .file_name()
            .to_str()
            .and_then(|s| Uuid::parse_str(s).ok())
        else {
            continue;
        };
        if !scope.file_type()?.is_dir() {
            continue;
        }
        let mut digests = HashSet::new();
        let mut blobs = Vec::new();
        for file in std::fs::read_dir(scope.path())?.flatten() {
            if !file.file_type()?.is_file() {
                continue;
            }
            let path = file.path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if path.extension().is_some_and(|e| e == "json") {
                let id = Uuid::parse_str(stem)?;
                if old(&path) && !retained.contains(&(scope_id, id)) {
                    std::fs::remove_file(path)?;
                } else {
                    let row: Upload = serde_json::from_slice(&std::fs::read(path)?)?;
                    digests.insert(row.digest);
                }
            } else if stem.len() == 64 && stem.bytes().all(|c| c.is_ascii_hexdigit()) && old(&path)
            {
                blobs.push((stem.to_owned(), path));
            }
        }
        for (digest, path) in blobs {
            if !digests.contains(&digest) {
                std::fs::remove_file(path)?;
            }
        }
        let _ = std::fs::remove_dir(scope.path());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_reencodes_image() {
        let mut image = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(3, 2)
            .write_to(&mut image, ImageFormat::Png)
            .unwrap();
        let encoded = image.into_inner();
        assert!(normalize("photo.png".into(), Some("image/jpeg"), encoded.clone()).is_err());
        let (meta, clean, document) = normalize("photo.png".into(), Some("image/png"), encoded)
            .ok()
            .unwrap();
        assert_eq!((meta.width, meta.height), (Some(3), Some(2)));
        assert_eq!(image::guess_format(&clean).unwrap(), ImageFormat::Png);
        assert!(document.is_none());
    }

    #[test]
    fn jpeg_orientation_matches_the_preview_for_ocr_and_stored_uploads() {
        use image::{codecs::jpeg::JpegEncoder, ImageEncoder, Rgb, RgbImage};
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new(&mut bytes);
        // Little-endian TIFF with a single EXIF Orientation tag, 6 = 90° clockwise.
        encoder
            .set_exif_metadata(vec![
                73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
            ])
            .unwrap();
        let image = RgbImage::from_fn(32, 16, |x, _| Rgb([if x < 16 { 0 } else { 255 }; 3]));
        encoder.encode_image(&image).unwrap();
        let direct = vision::decode(&bytes).unwrap();
        let (meta, clean, _) = normalize("photo.jpg".into(), Some("image/jpeg"), bytes)
            .ok()
            .unwrap();
        assert_eq!((meta.width, meta.height), (Some(16), Some(32)));
        for image in [direct, vision::decode(&clean).unwrap()] {
            let pixels = image.to_rgb8();
            assert_eq!(pixels.dimensions(), (16, 32));
            assert!(pixels[(8, 4)][0] < 32);
            assert!(pixels[(8, 24)][0] > 224);
        }
    }

    #[test]
    fn validates_document_and_uses_basename() {
        assert!(normalize("test.txt".into(), None, vec![0, 1]).is_err());
        let (meta, _, text) = normalize("../hello.csv".into(), None, b"a,b\n1,2".to_vec())
            .ok()
            .unwrap();
        assert_eq!(meta.name, "hello.csv");
        assert_eq!(text.as_deref(), Some("a,b\n1,2"));
        assert!(normalize("test.pdf".into(), None, b"fake".to_vec()).is_err());
    }
}
