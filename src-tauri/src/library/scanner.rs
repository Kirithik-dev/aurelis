use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use uuid::Uuid;
use walkdir::WalkDir;

use crate::audio::decoder::is_supported_audio_path;
use crate::domain::{ImportCandidate, LibraryFolder, ScanProgress, ScanSummary};
use crate::library::artwork::ArtworkCache;
use crate::library::repository::{normalize_path, LibraryRepository};
use crate::metadata::extract_metadata;

pub type ScanProgressCallback = Arc<dyn Fn(&ScanProgress) + Send + Sync>;

/// Runs a recursive MP3 discovery scan over `folders` without blocking the UI or audio threads.
pub fn run_scan(
    folders: Vec<LibraryFolder>,
    repo: &LibraryRepository,
    artwork_cache: &ArtworkCache,
    cancel_flag: &AtomicBool,
    on_progress: Option<&ScanProgressCallback>,
) -> ScanSummary {
    let scan_id = Uuid::new_v4().to_string();
    let mut seen_paths = HashSet::new();
    let mut candidates = Vec::new();
    let mut discovered = 0_usize;
    let mut processed = 0_usize;
    let mut unchanged = 0_usize;
    let mut updated = 0_usize;
    let mut error_count = 0_usize;

    for folder in &folders {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }

        let folder_path = Path::new(&folder.path);
        if !folder_path.is_dir() {
            tracing::warn!(folder_id = %folder.id, "Skipping inaccessible or missing folder");
            error_count += 1;
            continue;
        }

        for entry in WalkDir::new(folder_path).follow_links(false) {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }

            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    tracing::warn!(error = %err, "Skipping inaccessible directory entry");
                    error_count += 1;
                    continue;
                }
            };

            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();
            if !is_supported_audio_path(path) {
                continue;
            }

            let norm_path = normalize_path(path);
            if !seen_paths.insert(norm_path.clone()) {
                // Overlapping folder configuration: skip duplicate discovery of same physical file.
                continue;
            }

            discovered += 1;

            let fs_meta = match std::fs::metadata(path) {
                Ok(m) => m,
                Err(err) => {
                    tracing::warn!(error = %err, "Failed to stat audio file");
                    error_count += 1;
                    processed += 1;
                    continue;
                }
            };

            let file_size = fs_meta.len();
            let modified_ms = fs_meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);

            match repo.find_by_path(&norm_path) {
                Ok(Some(existing)) => {
                    if existing.file_size == file_size && existing.modified_ms == modified_ms {
                        if !existing.available {
                            let _ = repo.set_track_availability(&existing.id, true);
                        }
                        unchanged += 1;
                    } else {
                        match process_file_metadata(path, repo, artwork_cache) {
                            Ok((meta, art_hash)) => {
                                if repo
                                    .refresh_existing_track(
                                        &existing.id,
                                        file_size,
                                        modified_ms,
                                        &meta,
                                        art_hash.as_deref(),
                                    )
                                    .is_ok()
                                {
                                    updated += 1;
                                } else {
                                    error_count += 1;
                                }
                            }
                            Err(err) => {
                                tracing::warn!(error = %err, "Failed to refresh changed audio file");
                                error_count += 1;
                            }
                        }
                    }
                }
                Ok(None) => match process_file_metadata(path, repo, artwork_cache) {
                    Ok((meta, artwork_hash)) => {
                        let file_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("unknown.mp3")
                            .to_string();

                        let dup = repo
                            .find_potential_duplicate(
                                file_size,
                                meta.duration_ms,
                                &meta.title,
                                &meta.artist,
                            )
                            .ok()
                            .flatten();

                        let (possible_duplicate_of, duplicate_reason) = match dup {
                            Some((id, reason)) => (Some(id), Some(reason)),
                            None => (None, None),
                        };

                        candidates.push(ImportCandidate {
                            candidate_id: Uuid::new_v4().to_string(),
                            folder_id: Some(folder.id.clone()),
                            file_path: norm_path,
                            file_name,
                            file_size,
                            modified_ms,
                            format: meta.format,
                            title: meta.title,
                            artist: meta.artist,
                            album: meta.album,
                            album_artist: meta.album_artist,
                            track_number: meta.track_number,
                            release_year: meta.release_year,
                            duration_ms: meta.duration_ms,
                            sample_rate: meta.sample_rate,
                            channels: meta.channels,
                            artwork_hash,
                            possible_duplicate_of,
                            duplicate_reason,
                        });
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, "Skipping corrupt or unreadable MP3 during scan");
                        error_count += 1;
                    }
                },
                Err(err) => {
                    tracing::warn!(error = %err, "Database lookup failed during scan");
                    error_count += 1;
                }
            }

            processed += 1;
            if processed % 10 == 0 {
                if let Some(cb) = on_progress {
                    cb(&ScanProgress {
                        scan_id: scan_id.clone(),
                        discovered,
                        processed,
                        errors: error_count,
                        current_folder: folder.name.clone(),
                    });
                }
            }
        }

        let _ = repo.touch_folder_scanned(&folder.id);
    }

    let cancelled = cancel_flag.load(Ordering::Relaxed);
    let marked_missing = if !cancelled {
        let folder_ids: Vec<String> = folders.iter().map(|f| f.id.clone()).collect();
        repo.mark_missing_in_folders(&folder_ids, &seen_paths)
            .unwrap_or(0)
    } else {
        0
    };

    if let Some(cb) = on_progress {
        cb(&ScanProgress {
            scan_id: scan_id.clone(),
            discovered,
            processed,
            errors: error_count,
            current_folder: String::new(),
        });
    }

    let status_label = if cancelled { "cancelled" } else { "completed" };
    let _ = repo.record_scan_result(&scan_id, status_label, discovered, 0, 0, error_count);

    ScanSummary {
        scan_id,
        cancelled,
        discovered,
        unchanged,
        updated,
        marked_missing,
        error_count,
        candidates,
    }
}

/// Scans an explicit list of user-selected audio files for Import Review.
pub fn scan_individual_files(
    paths: Vec<PathBuf>,
    repo: &LibraryRepository,
    artwork_cache: &ArtworkCache,
    cancel_flag: &AtomicBool,
    on_progress: Option<&ScanProgressCallback>,
) -> ScanSummary {
    let scan_id = Uuid::new_v4().to_string();
    let mut seen_paths = HashSet::new();
    let mut candidates = Vec::new();
    let mut discovered = 0_usize;
    let mut processed = 0_usize;
    let mut unchanged = 0_usize;
    let mut updated = 0_usize;
    let mut error_count = 0_usize;

    for path in &paths {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        if !path.is_file() || !is_supported_audio_path(path) {
            error_count += 1;
            continue;
        }

        let norm_path = normalize_path(path);
        if !seen_paths.insert(norm_path.clone()) {
            continue;
        }
        discovered += 1;

        let Ok(fs_meta) = std::fs::metadata(path) else {
            error_count += 1;
            processed += 1;
            continue;
        };
        let file_size = fs_meta.len();
        let modified_ms = fs_meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        match repo.find_by_path(&norm_path) {
            Ok(Some(existing)) => {
                if existing.file_size == file_size && existing.modified_ms == modified_ms {
                    if !existing.available {
                        let _ = repo.set_track_availability(&existing.id, true);
                    }
                    unchanged += 1;
                } else if let Ok((meta, art_hash)) =
                    process_file_metadata(path, repo, artwork_cache)
                {
                    if repo
                        .refresh_existing_track(
                            &existing.id,
                            file_size,
                            modified_ms,
                            &meta,
                            art_hash.as_deref(),
                        )
                        .is_ok()
                    {
                        updated += 1;
                    } else {
                        error_count += 1;
                    }
                } else {
                    error_count += 1;
                }
            }
            Ok(None) => match process_file_metadata(path, repo, artwork_cache) {
                Ok((meta, artwork_hash)) => {
                    let file_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let dup = repo
                        .find_potential_duplicate(
                            file_size,
                            meta.duration_ms,
                            &meta.title,
                            &meta.artist,
                        )
                        .ok()
                        .flatten();
                    let (possible_duplicate_of, duplicate_reason) = match dup {
                        Some((id, reason)) => (Some(id), Some(reason)),
                        None => (None, None),
                    };

                    candidates.push(ImportCandidate {
                        candidate_id: Uuid::new_v4().to_string(),
                        folder_id: None,
                        file_path: norm_path,
                        file_name,
                        file_size,
                        modified_ms,
                        format: meta.format,
                        title: meta.title,
                        artist: meta.artist,
                        album: meta.album,
                        album_artist: meta.album_artist,
                        track_number: meta.track_number,
                        release_year: meta.release_year,
                        duration_ms: meta.duration_ms,
                        sample_rate: meta.sample_rate,
                        channels: meta.channels,
                        artwork_hash,
                        possible_duplicate_of,
                        duplicate_reason,
                    });
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Skipping unreadable audio file");
                    error_count += 1;
                }
            },
            Err(_) => error_count += 1,
        }

        processed += 1;
    }

    if let Some(cb) = on_progress {
        cb(&ScanProgress {
            scan_id: scan_id.clone(),
            discovered,
            processed,
            errors: error_count,
            current_folder: "Selected files".into(),
        });
    }

    let cancelled = cancel_flag.load(Ordering::Relaxed);
    let _ = repo.record_scan_result(
        &scan_id,
        if cancelled { "cancelled" } else { "completed" },
        discovered,
        0,
        0,
        error_count,
    );

    ScanSummary {
        scan_id,
        cancelled,
        discovered,
        unchanged,
        updated,
        marked_missing: 0,
        error_count,
        candidates,
    }
}

fn process_file_metadata(
    path: &Path,
    repo: &LibraryRepository,
    artwork_cache: &ArtworkCache,
) -> Result<(crate::metadata::ExtractedMetadata, Option<String>), crate::errors::AppError> {
    let meta = extract_metadata(path)?;
    let mut artwork_hash = None;

    if let Some(art) = &meta.artwork {
        if let Ok(cached) = artwork_cache.store(&art.bytes, &art.mime_type) {
            let _ = repo.record_artwork(&cached);
            artwork_hash = Some(cached.hash);
        }
    }

    Ok((meta, artwork_hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::database::Database;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_scan_test_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovers_mp3s_isolates_corrupt_files_and_marks_missing() {
        let root = temp_dir("scan");
        let music_dir = root.join("music");
        let sub_dir = music_dir.join("nested");
        let art_dir = root.join("art");
        std::fs::create_dir_all(&sub_dir).unwrap();
        std::fs::create_dir_all(&art_dir).unwrap();

        let valid_mp3 = sub_dir.join("Nested Song.mp3");
        let corrupt_mp3 = music_dir.join("Corrupt.mp3");
        let ignored_txt = music_dir.join("notes.txt");
        write_test_mp3(&valid_mp3, 20);
        std::fs::write(&corrupt_mp3, b"not valid mp3").unwrap();
        std::fs::write(&ignored_txt, b"ignore me").unwrap();

        let db = Database::open(&root.join("library.db")).unwrap();
        let repo = LibraryRepository::new(db);
        let cache = ArtworkCache::new(art_dir);
        let folder = repo.register_folder(&music_dir).unwrap();
        let cancel = AtomicBool::new(false);

        let summary = run_scan(vec![folder.clone()], &repo, &cache, &cancel, None);
        assert!(!summary.cancelled);
        assert_eq!(summary.discovered, 2);
        assert_eq!(summary.error_count, 1);
        assert_eq!(summary.candidates.len(), 1);
        assert_eq!(summary.candidates[0].title, "Nested Song");

        // Commit the valid candidate.
        let decisions = vec![crate::domain::ImportDecision {
            candidate_id: summary.candidates[0].candidate_id.clone(),
            action: crate::domain::ImportAction::Import,
            title_override: None,
        }];
        repo.commit_import(&summary.candidates, &decisions).unwrap();
        assert_eq!(repo.list_tracks().unwrap().len(), 1);

        // Delete the file from disk and rescan -> track marked unavailable, not deleted.
        std::fs::remove_file(&valid_mp3).unwrap();
        let summary2 = run_scan(vec![folder], &repo, &cache, &cancel, None);
        assert_eq!(summary2.marked_missing, 1);
        let tracks = repo.list_tracks().unwrap();
        assert_eq!(tracks.len(), 0);
        let all_tracks = repo.list_all_tracks().unwrap();
        assert_eq!(all_tracks.len(), 1);
        assert!(!all_tracks[0].available);

        let _ = std::fs::remove_dir_all(&root);
    }
}
