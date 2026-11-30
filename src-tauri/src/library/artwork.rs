use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use sha2::{Digest, Sha256};

use crate::errors::AppError;

/// Cached artwork descriptor stored in SQLite.
#[derive(Debug, Clone)]
pub struct CachedArtwork {
    pub hash: String,
    pub file_name: String,
    pub mime_type: String,
    pub byte_size: u64,
}

const MAX_COVER_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

/// Detects a supported image MIME type (`image/png`, `image/jpeg`, `image/webp`) from magic bytes.
pub fn detect_supported_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Reads and validates a user-selected cover image without copying or altering the original file.
pub fn read_validated_cover_image(
    path: &Path,
) -> Result<(Vec<u8>, &'static str, String), AppError> {
    if !path.is_file() {
        return Err(AppError::FileNotFound(format!(
            "Selected image file does not exist: {}",
            path.display()
        )));
    }

    let metadata = std::fs::metadata(path).map_err(|err| {
        AppError::Storage(format!(
            "Unable to inspect selected image {}: {err}",
            path.display()
        ))
    })?;
    if metadata.len() == 0 {
        return Err(AppError::InvalidInput(
            "Selected image file is empty.".into(),
        ));
    }
    if metadata.len() > MAX_COVER_IMAGE_BYTES {
        return Err(AppError::InvalidInput(
            "Selected image exceeds the 25 MB cover size limit.".into(),
        ));
    }

    let bytes = std::fs::read(path).map_err(|err| {
        AppError::Storage(format!(
            "Failed to read selected image {}: {err}",
            path.display()
        ))
    })?;

    let mime = detect_supported_image_mime(&bytes).ok_or_else(|| {
        AppError::InvalidInput(
            "Unsupported image format. Please choose a valid PNG, JPG/JPEG, or WEBP file.".into(),
        )
    })?;

    let data_url = encode_data_url(&bytes, mime);
    Ok((bytes, mime, data_url))
}

/// Encodes raw image bytes as a base64 `data:` URL for safe WebView previewing/rendering.
pub fn encode_data_url(bytes: &[u8], mime_type: &str) -> String {
    let encoded = BASE64.encode(bytes);
    format!("data:{mime_type};base64,{encoded}")
}

/// Manages content-addressed artwork files under `%LOCALAPPDATA%\AURELIS\cache\artwork\`.
#[derive(Debug, Clone)]
pub struct ArtworkCache {
    cache_dir: PathBuf,
}

impl ArtworkCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    /// Stores `bytes` under its SHA-256 content hash if not already cached.
    pub fn store(&self, bytes: &[u8], mime_type: &str) -> Result<CachedArtwork, AppError> {
        if bytes.is_empty() {
            return Err(AppError::InvalidInput("Artwork payload is empty.".into()));
        }

        let normalized_mime = normalize_mime(mime_type, bytes);
        let ext = extension_for_mime(&normalized_mime);
        let hash = sha256_hex(bytes);
        let file_name = format!("{hash}.{ext}");
        let target_path = self.cache_dir.join(&file_name);

        if !target_path.exists() {
            std::fs::write(&target_path, bytes).map_err(|err| {
                AppError::Storage(format!(
                    "Failed to write cached artwork {}: {err}",
                    target_path.display()
                ))
            })?;
        }

        Ok(CachedArtwork {
            hash,
            file_name,
            mime_type: normalized_mime,
            byte_size: bytes.len() as u64,
        })
    }

    /// Reads cached artwork by `hash` and returns a `data:` URL for safe WebView rendering.
    pub fn read_data_url(
        &self,
        hash: &str,
        file_name: &str,
        mime_type: &str,
    ) -> Result<Option<String>, AppError> {
        if !is_valid_hex_hash(hash)
            || file_name.contains("..")
            || file_name.contains('/')
            || file_name.contains('\\')
        {
            return Err(AppError::InvalidInput("Invalid artwork identifier.".into()));
        }

        let path = self.cache_dir.join(file_name);
        if !path.is_file() {
            return Ok(None);
        }

        let bytes = std::fs::read(&path).map_err(|err| {
            AppError::Storage(format!(
                "Failed to read cached artwork {}: {err}",
                path.display()
            ))
        })?;

        Ok(Some(encode_data_url(&bytes, mime_type)))
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Safely deletes an orphaned cached artwork file from `%LOCALAPPDATA%\AURELIS\cache\artwork\`.
    pub fn remove_file(&self, file_name: &str) {
        if file_name.is_empty()
            || file_name.contains("..")
            || file_name.contains('/')
            || file_name.contains('\\')
        {
            return;
        }
        let path = self.cache_dir.join(file_name);
        if path.is_file() {
            if let Err(err) = std::fs::remove_file(&path) {
                tracing::warn!(path = %path.display(), error = %err, "Failed to remove orphaned artwork file");
            }
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn is_valid_hex_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn normalize_mime(mime: &str, bytes: &[u8]) -> String {
    let lower = mime.trim().to_ascii_lowercase();
    if lower == "image/png" || bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png".to_string()
    } else if lower == "image/webp" {
        "image/webp".to_string()
    } else {
        "image/jpeg".to_string()
    }
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/webp" => "webp",
        _ => "jpg",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_and_deduplicates_artwork_by_content_hash() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_art_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cache = ArtworkCache::new(dir.clone());
        let png_bytes = b"\x89PNG\r\n\x1a\nfake-png-payload";

        let first = cache.store(png_bytes, "image/png").expect("store first");
        let second = cache
            .store(png_bytes, "image/png")
            .expect("store duplicate");
        assert_eq!(first.hash, second.hash);
        assert_eq!(first.file_name, second.file_name);
        assert!(dir.join(&first.file_name).is_file());

        let data_url = cache
            .read_data_url(&first.hash, &first.file_name, &first.mime_type)
            .expect("read data url")
            .expect("exists");
        assert!(data_url.starts_with("data:image/png;base64,"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
