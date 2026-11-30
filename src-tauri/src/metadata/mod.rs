use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;

use crate::audio::decoder::format_label_for_path;
use crate::errors::AppError;

/// Extracted embedded artwork bytes and MIME type.
#[derive(Debug, Clone)]
pub struct ExtractedArtwork {
    pub bytes: Vec<u8>,
    pub mime_type: String,
}

/// Read-only metadata extracted from a local audio file.
#[derive(Debug, Clone)]
pub struct ExtractedMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub release_year: Option<u32>,
    pub duration_ms: Option<u64>,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub artwork: Option<ExtractedArtwork>,
}

/// Reads metadata and embedded artwork from `path` without modifying the source file.
pub fn extract_metadata(path: &Path) -> Result<ExtractedMetadata, AppError> {
    if !path.is_file() {
        return Err(AppError::FileNotFound(path.display().to_string()));
    }

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled Track")
        .to_string();

    let probe = Probe::open(path)
        .map_err(|err| {
            AppError::UnsupportedOrCorruptAudio(format!("Unable to open {}: {err}", path.display()))
        })?
        .options(ParseOptions::new().read_cover_art(true));

    let tagged_file = probe.read().map_err(|err| {
        AppError::UnsupportedOrCorruptAudio(format!(
            "Unable to parse audio metadata in {}: {err}",
            path.display()
        ))
    })?;

    let properties = tagged_file.properties();
    let duration_ms = {
        let dur = properties.duration();
        if dur.is_zero() {
            None
        } else {
            Some(dur.as_millis() as u64)
        }
    };
    let sample_rate = properties.sample_rate();
    let channels = properties.channels().map(u16::from);

    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);

    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());

    let album_artist = tag
        .and_then(|t| t.get_string(&lofty::tag::ItemKey::AlbumArtist))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let track_number = tag.and_then(|t| t.track());
    let release_year = tag.and_then(|t| t.year()).filter(|y| *y > 0);

    let artwork = tag
        .and_then(|t| t.pictures().first())
        .filter(|pic| !pic.data().is_empty())
        .map(|pic| {
            let mime = pic
                .mime_type()
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| "image/jpeg".to_string());
            ExtractedArtwork {
                bytes: pic.data().to_vec(),
                mime_type: mime,
            }
        });

    Ok(ExtractedMetadata {
        title,
        artist,
        album,
        album_artist,
        track_number,
        release_year,
        duration_ms,
        format: format_label_for_path(path).to_string(),
        sample_rate,
        channels,
        artwork,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use std::path::PathBuf;

    fn temp_mp3(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_meta_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir.join(name)
    }

    #[test]
    fn extracts_fallback_metadata_when_tags_are_missing() {
        let path = temp_mp3("No Tags Song.mp3");
        write_test_mp3(&path, 20);

        let meta = extract_metadata(&path).expect("extract fallback metadata");
        assert_eq!(meta.title, "No Tags Song");
        assert_eq!(meta.artist, "Unknown Artist");
        assert_eq!(meta.album, "Unknown Album");
        assert_eq!(meta.format, "MP3");
        assert_eq!(meta.sample_rate, Some(44_100));
        assert_eq!(meta.channels, Some(2));
        assert!(meta.artwork.is_none());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_corrupt_file_gracefully() {
        let path = temp_mp3("corrupt_meta.mp3");
        std::fs::write(&path, b"corrupted non-audio bytes").unwrap();

        let res = extract_metadata(&path);
        assert!(matches!(res, Err(AppError::UnsupportedOrCorruptAudio(_))));

        let _ = std::fs::remove_file(&path);
    }
}
