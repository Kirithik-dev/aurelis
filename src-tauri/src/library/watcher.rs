use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::errors::AppError;
use crate::library::repository::{
    normalize_comparable_path, IntegrityCheckResult, LibraryRepository,
};

const DEBOUNCE_WINDOW: Duration = Duration::from_millis(250);
const MAX_DEBOUNCE_WAIT: Duration = Duration::from_millis(1_000);
const SUPPRESS_TTL: Duration = Duration::from_secs(2);

pub type IntegrityReconcileCallback = Arc<dyn Fn(IntegrityCheckResult) + Send + Sync>;

enum WatcherCommand {
    FsEvents {
        paths: Vec<PathBuf>,
        need_rescan: bool,
    },
    IgnorePaths(Vec<PathBuf>),
    SyncWatches,
    Shutdown,
}

/// Live filesystem watcher that reconciles external deletions, renames, moves,
/// and restorations against SQLite without full-library scans.
pub struct LibraryWatcher {
    tx: Sender<WatcherCommand>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl LibraryWatcher {
    /// Starts the background filesystem watcher and immediately syncs watched directories.
    pub fn start(
        repo: LibraryRepository,
        on_reconciled: IntegrityReconcileCallback,
    ) -> Result<Self, AppError> {
        let (tx, rx) = mpsc::channel::<WatcherCommand>();
        let watcher_tx = tx.clone();

        let notify_watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            match res {
                Ok(event) => {
                    let need_rescan = event.need_rescan();
                    if need_rescan || is_relevant_event(&event) {
                        let _ = watcher_tx.send(WatcherCommand::FsEvents {
                            paths: event.paths,
                            need_rescan,
                        });
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Filesystem watcher error; scheduling integrity check");
                    let _ = watcher_tx.send(WatcherCommand::FsEvents {
                        paths: Vec::new(),
                        need_rescan: true,
                    });
                }
            }
        })
        .map_err(|err| AppError::Internal(format!("Failed to initialize filesystem watcher: {err}")))?;

        let handle = std::thread::Builder::new()
            .name("aurelis-fs-watcher".into())
            .spawn(move || {
                run_watcher_loop(rx, notify_watcher, repo, on_reconciled);
            })
            .map_err(|err| AppError::Internal(format!("Failed to spawn watcher thread: {err}")))?;

        let _ = tx.send(WatcherCommand::SyncWatches);

        Ok(Self {
            tx,
            thread: Mutex::new(Some(handle)),
        })
    }

    /// Refreshes the set of watched folders and parent directories from the repository.
    pub fn sync_watches(&self) {
        let _ = self.tx.send(WatcherCommand::SyncWatches);
    }

    /// Temporarily suppresses watcher events for paths deleted internally by AURELIS.
    pub fn ignore_paths(&self, paths: &[PathBuf]) {
        if !paths.is_empty() {
            let _ = self.tx.send(WatcherCommand::IgnorePaths(paths.to_vec()));
        }
    }

    /// Stops the filesystem watcher and waits cleanly for the background thread to exit.
    pub fn shutdown(&self) {
        let _ = self.tx.send(WatcherCommand::Shutdown);
        if let Ok(mut guard) = self.thread.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

fn is_relevant_event(event: &Event) -> bool {
    matches!(
        event.kind,
        EventKind::Remove(_)
            | EventKind::Create(_)
            | EventKind::Modify(ModifyKind::Name(_))
            | EventKind::Other
            | EventKind::Any
    )
}

fn run_watcher_loop(
    rx: mpsc::Receiver<WatcherCommand>,
    mut watcher: RecommendedWatcher,
    repo: LibraryRepository,
    on_reconciled: IntegrityReconcileCallback,
) {
    let mut watched: HashMap<PathBuf, RecursiveMode> = HashMap::new();
    let mut pending_paths: Vec<PathBuf> = Vec::new();
    let mut ignored_until: HashMap<String, Instant> = HashMap::new();
    let mut full_integrity_needed = false;
    let mut first_event_at: Option<Instant> = None;
    let mut last_event_at: Option<Instant> = None;

    sync_watch_targets(&mut watcher, &repo, &mut watched);

    loop {
        let timeout = match (first_event_at, last_event_at) {
            (Some(first), Some(last)) => {
                let since_last = last.elapsed();
                let since_first = first.elapsed();
                if since_last >= DEBOUNCE_WINDOW || since_first >= MAX_DEBOUNCE_WAIT {
                    Duration::ZERO
                } else {
                    let rem_debounce = DEBOUNCE_WINDOW.saturating_sub(since_last);
                    let rem_max = MAX_DEBOUNCE_WAIT.saturating_sub(since_first);
                    rem_debounce.min(rem_max)
                }
            }
            _ => Duration::from_secs(60),
        };

        let msg = if timeout.is_zero() {
            Err(RecvTimeoutError::Timeout)
        } else {
            rx.recv_timeout(timeout)
        };

        match msg {
            Ok(WatcherCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(WatcherCommand::SyncWatches) => {
                sync_watch_targets(&mut watcher, &repo, &mut watched);
            }
            Ok(WatcherCommand::IgnorePaths(paths)) => {
                let until = Instant::now() + SUPPRESS_TTL;
                for p in paths {
                    ignored_until.insert(normalize_comparable_path(&p.to_string_lossy()), until);
                }
            }
            Ok(WatcherCommand::FsEvents { paths, need_rescan }) => {
                let now = Instant::now();
                ignored_until.retain(|_, exp| *exp > now);

                let filtered: Vec<PathBuf> = paths
                    .into_iter()
                    .filter(|p| {
                        let key = normalize_comparable_path(&p.to_string_lossy());
                        ignored_until.get(&key).map_or(true, |exp| *exp <= now)
                    })
                    .collect();

                if !need_rescan && filtered.is_empty() {
                    continue;
                }

                if first_event_at.is_none() {
                    first_event_at = Some(now);
                }
                last_event_at = Some(now);
                if need_rescan || filtered.is_empty() {
                    full_integrity_needed = true;
                } else {
                    pending_paths.extend(filtered);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if first_event_at.is_some() {
                    reconcile_pending(
                        &repo,
                        &mut pending_paths,
                        &mut full_integrity_needed,
                        &on_reconciled,
                    );
                    sync_watch_targets(&mut watcher, &repo, &mut watched);
                    first_event_at = None;
                    last_event_at = None;
                }
            }
        }
    }
}

fn reconcile_pending(
    repo: &LibraryRepository,
    pending_paths: &mut Vec<PathBuf>,
    full_integrity_needed: &mut bool,
    on_reconciled: &IntegrityReconcileCallback,
) {
    let run_full = *full_integrity_needed;
    *full_integrity_needed = false;

    let mut seen = HashSet::new();
    let unique_paths: Vec<PathBuf> = pending_paths
        .drain(..)
        .filter(|p| seen.insert(p.clone()))
        .collect();

    let result = if run_full {
        repo.verify_files_integrity_detailed()
    } else {
        repo.verify_paths_integrity(&unique_paths)
    };

    match result {
        Ok(report) => {
            if !report.missing_ids.is_empty() || !report.restored_ids.is_empty() {
                tracing::info!(
                    missing = report.missing_ids.len(),
                    restored = report.restored_ids.len(),
                    "Live filesystem sync reconciled library availability"
                );
                on_reconciled(report);
            }
        }
        Err(err) => {
            tracing::warn!(error = %err, "Live filesystem integrity reconciliation failed");
        }
    }
}

fn sync_watch_targets(
    watcher: &mut RecommendedWatcher,
    repo: &LibraryRepository,
    watched: &mut HashMap<PathBuf, RecursiveMode>,
) {
    let Ok((recursive_roots, parent_dirs)) = repo.list_watch_targets() else {
        return;
    };

    let mut desired: HashMap<PathBuf, RecursiveMode> = HashMap::new();
    for dir in parent_dirs {
        desired.insert(dir, RecursiveMode::NonRecursive);
    }
    for root in recursive_roots {
        desired.insert(root, RecursiveMode::Recursive);
    }

    let to_remove: Vec<PathBuf> = watched
        .iter()
        .filter(|(path, mode)| desired.get(*path) != Some(*mode))
        .map(|(path, _)| path.clone())
        .collect();

    for path in to_remove {
        let _ = watcher.unwatch(&path);
        watched.remove(&path);
    }

    for (path, mode) in desired {
        if watched.get(&path) == Some(&mode) {
            continue;
        }
        match watcher.watch(&path, mode) {
            Ok(()) => {
                watched.insert(path, mode);
            }
            Err(err) => {
                tracing::warn!(path = %path.display(), error = %err, "Failed to watch directory");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::database::Database;
    use crate::domain::{ImportAction, ImportDecision};
    use crate::filesystem::AppPaths;
    use crate::library::artwork::ArtworkCache;
    use crate::library::scanner::run_scan;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn watcher_detects_live_delete_restore_and_rename() {
        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_watcher_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let music_dir = root.join("music");
        std::fs::create_dir_all(&music_dir).unwrap();
        let mp3_a = music_dir.join("LiveA.mp3");
        let mp3_b = music_dir.join("LiveB.mp3");
        write_test_mp3(&mp3_a, 15);
        write_test_mp3(&mp3_b, 15);

        let paths = AppPaths::from_root_and_create(root.clone()).unwrap();
        let db = Database::open(&paths.db_path).unwrap();
        let repo = LibraryRepository::new(db.clone());
        let cache = ArtworkCache::new(paths.artwork_cache_dir);
        let folder = repo.register_folder(&music_dir).unwrap();

        let summary = run_scan(vec![folder], &repo, &cache, &AtomicBool::new(false), None);
        assert_eq!(summary.candidates.len(), 2);
        let decisions: Vec<ImportDecision> = summary
            .candidates
            .iter()
            .map(|c| ImportDecision {
                candidate_id: c.candidate_id.clone(),
                action: ImportAction::Import,
                title_override: None,
            })
            .collect();
        repo.commit_import(&summary.candidates, &decisions).unwrap();
        assert_eq!(repo.list_tracks().unwrap().len(), 2);

        let events: Arc<Mutex<Vec<IntegrityCheckResult>>> = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        let watcher = LibraryWatcher::start(
            repo.clone(),
            Arc::new(move |res| {
                events_cb.lock().unwrap().push(res);
            }),
        )
        .expect("start watcher");

        // Give Windows ReadDirectoryChangesW a brief moment to register the watch.
        std::thread::sleep(Duration::from_millis(200));

        // 1. Delete LiveA.mp3 -> becomes unavailable immediately after debounce.
        std::fs::remove_file(&mp3_a).unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if repo.list_tracks().unwrap().len() == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(repo.list_tracks().unwrap().len(), 1);
        assert_eq!(repo.list_tracks().unwrap()[0].file_name, "LiveB.mp3");

        // 2. Rename LiveB.mp3 -> LiveB_renamed.mp3 -> old tracked path becomes unavailable.
        let mp3_b_renamed = music_dir.join("LiveB_renamed.mp3");
        std::fs::rename(&mp3_b, &mp3_b_renamed).unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if repo.list_tracks().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(repo.list_tracks().unwrap().is_empty());

        // 3. Rename back -> track is automatically restored as available.
        std::fs::rename(&mp3_b_renamed, &mp3_b).unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if repo.list_tracks().unwrap().len() == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(repo.list_tracks().unwrap().len(), 1);
        assert!(!events.lock().unwrap().is_empty());

        watcher.shutdown();
        db.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
