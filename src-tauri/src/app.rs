use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Emitter, Manager, RunEvent};

use crate::air::AirService;
use crate::database::Database;
use crate::domain::PlaybackSnapshot;
use crate::errors::AppError;
use crate::filesystem::AppPaths;
use crate::logging::init_logging;
use crate::services::{
    LibraryService, PlaybackService, PlaylistService, SettingsService, SystemService,
};

/// Application state managed by Tauri.
pub struct AppState {
    pub app_paths: AppPaths,
    pub database: Database,
    pub system_service: SystemService,
    pub settings_service: SettingsService,
    pub library_service: Arc<LibraryService>,
    pub playlist_service: PlaylistService,
    pub playback_service: Arc<PlaybackService>,
    pub air_service: Arc<AirService>,
}

impl AppState {
    /// Initializes AURELIS core services in a deterministic startup order:
    /// paths -> logging -> database/migrations -> settings -> library -> playlists -> playback -> air.
    pub fn initialize(
        app_paths: AppPaths,
        on_state_change: Option<crate::audio::StateChangeCallback>,
    ) -> Result<Self, AppError> {
        let database = Database::open(&app_paths.db_path)?;
        let settings_service = SettingsService::new(database.clone())?;
        let initial_settings = settings_service.get_settings()?;
        let library_service = Arc::new(LibraryService::new(
            database.clone(),
            app_paths.artwork_cache_dir.clone(),
        ));
        let _ = library_service.verify_files_integrity();
        let playlist_service =
            PlaylistService::new(database.clone(), app_paths.artwork_cache_dir.clone());

        let playback_service = Arc::new(PlaybackService::new_with_processing(
            initial_settings.audio_processing.clone(),
            on_state_change,
        ));
        let _ = playback_service.set_volume(initial_settings.default_volume);
        let _ = playback_service.set_mute(initial_settings.muted);

        let mut frontend_roots =
            vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                frontend_roots.push(dir.join("frontend"));
                frontend_roots.push(dir.to_path_buf());
            }
        }
        let air_service = AirService::new(
            database.clone(),
            app_paths.root_dir.join("air-certs"),
            frontend_roots,
            initial_settings.air.clone(),
            Arc::clone(&playback_service),
            Arc::clone(&library_service),
        );

        tracing::info!(
            schema_version = database.schema_version().unwrap_or(0),
            "AURELIS foundation initialized"
        );

        Ok(Self {
            app_paths,
            database,
            system_service: SystemService::new(),
            settings_service,
            library_service,
            playlist_service,
            playback_service,
            air_service,
        })
    }

    /// Performs ordered resource cleanup on shutdown.
    pub fn shutdown(&self) {
        tracing::info!("Shutting down AURELIS foundation");
        self.air_service.shutdown();
        self.library_service.shutdown();
        self.database.shutdown();
    }
}

/// Configures and runs the AURELIS Tauri application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let app_paths = AppPaths::resolve_and_create()?;
            init_logging(&app_paths.logs_dir)?;

            let handle = app.handle().clone();
            let on_state_change: Arc<dyn Fn(&PlaybackSnapshot) + Send + Sync> =
                Arc::new(move |snapshot| {
                    let enriched = if let Some(st) = handle.try_state::<AppState>() {
                        st.playback_service.enrich_snapshot(snapshot.clone())
                    } else {
                        snapshot.clone()
                    };
                    let _ = handle.emit("playback://state-changed", &enriched);

                    if snapshot.status == crate::domain::PlaybackStatus::Completed {
                        let next_handle = handle.clone();
                        std::thread::spawn(move || {
                            if let Some(st) = next_handle.try_state::<AppState>() {
                                if let Ok(Some(started_id)) =
                                    st.playback_service.handle_track_completed()
                                {
                                    let _ = st.library_service.record_play(&started_id);
                                }
                            }
                        });
                    }
                });

            let state = AppState::initialize(app_paths, Some(on_state_change))?;
            state.air_service.bind_app_handle(app.handle().clone());

            // Initialize global low-level push-to-detect keyboard hook & global controls
            let air_svc_for_hook = Arc::clone(&state.air_service);
            let initial_settings = state.settings_service.get_settings().unwrap_or_default();

            // Wire playback action callback for global media keys & shortcuts
            let pb_for_hook = Arc::clone(&state.playback_service);
            let app_for_hook = app.handle().clone();
            crate::air::shortcut::set_playback_callback(Arc::new(
                move |action: &str| match action {
                    "toggle_play_pause" => {
                        if let Ok(st) = pb_for_hook.get_state() {
                            let res = if st.status == crate::domain::PlaybackStatus::Playing {
                                pb_for_hook.pause()
                            } else {
                                pb_for_hook.resume().or_else(|_| pb_for_hook.play())
                            };
                            if let Ok(snap) = res {
                                let _ = app_for_hook.emit("playback://state-changed", &snap);
                            }
                        }
                    }
                    "next_track" => {
                        if let Ok((_, snap)) = pb_for_hook.next() {
                            let _ = app_for_hook.emit("playback://state-changed", &snap);
                        }
                    }
                    "prev_track" => {
                        if let Ok((_, snap)) = pb_for_hook.previous() {
                            let _ = app_for_hook.emit("playback://state-changed", &snap);
                        }
                    }
                    "volume_up" => {
                        if let Ok(st) = pb_for_hook.get_state() {
                            let new_vol = (st.volume + 0.05).min(1.0);
                            if let Ok(snap) = pb_for_hook.set_volume(new_vol) {
                                let _ = app_for_hook.emit("playback://state-changed", &snap);
                            }
                        }
                    }
                    "volume_down" => {
                        if let Ok(st) = pb_for_hook.get_state() {
                            let new_vol = (st.volume - 0.05).max(0.0);
                            if let Ok(snap) = pb_for_hook.set_volume(new_vol) {
                                let _ = app_for_hook.emit("playback://state-changed", &snap);
                            }
                        }
                    }
                    "toggle_mute" => {
                        if let Ok(st) = pb_for_hook.get_state() {
                            if let Ok(snap) = pb_for_hook.set_mute(!st.muted) {
                                let _ = app_for_hook.emit("playback://state-changed", &snap);
                            }
                        }
                    }
                    _ => {}
                },
            ));

            crate::air::shortcut::init_global_shortcut_listener(
                app.handle().clone(),
                Arc::new(move || {
                    air_svc_for_hook
                        .get_status()
                        .map(|s| s.active)
                        .unwrap_or(false)
                }),
                &initial_settings.air.activation_shortcut,
                &initial_settings.global_controls,
            );

            let watcher_handle = app.handle().clone();
            if let Err(err) = state.library_service.start_watcher(Arc::new(move |report| {
                if let Some(st) = watcher_handle.try_state::<AppState>() {
                    crate::commands::library_commands::emit_library_reconciliation(
                        &watcher_handle,
                        &st,
                        report,
                        "filesystem",
                    );
                }
            })) {
                tracing::warn!(error = %err, "Live filesystem watcher disabled");
            }
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::system_commands::system_get_app_info,
            crate::commands::system_commands::system_get_user_greeting,
            crate::commands::system_commands::system_uninstall_app,
            crate::commands::system_commands::system_reset_app_data,
            crate::commands::system_commands::window_minimize,
            crate::commands::system_commands::window_toggle_maximize,
            crate::commands::system_commands::window_close,
            crate::commands::system_commands::window_is_maximized,
            crate::commands::settings_commands::settings_get,
            crate::commands::settings_commands::settings_update,
            crate::commands::settings_commands::settings_reset,
            crate::commands::settings_commands::system_get_data_paths,
            crate::commands::library_commands::library_pick_files,
            crate::commands::library_commands::library_scan_files,
            crate::commands::library_commands::library_pick_folder,
            crate::commands::library_commands::library_list_folders,
            crate::commands::library_commands::library_add_and_scan_folder,
            crate::commands::library_commands::library_remove_folder,
            crate::commands::library_commands::library_rescan,
            crate::commands::library_commands::library_cancel_scan,
            crate::commands::library_commands::library_confirm_import,
            crate::commands::library_commands::library_list_tracks,
            crate::commands::library_commands::library_get_recently_added,
            crate::commands::library_commands::library_get_random_tracks,
            crate::commands::library_commands::library_get_recently_played,
            crate::commands::library_commands::library_get_popular_tracks,
            crate::commands::library_commands::library_search_tracks,
            crate::commands::library_commands::library_get_artwork,
            crate::commands::library_commands::library_play_track,
            crate::commands::library_commands::library_verify_integrity,
            crate::commands::library_commands::library_remove_unavailable,
            crate::commands::library_commands::library_remove_track,
            crate::commands::library_commands::library_delete_tracks,
            crate::commands::library_commands::favorites_toggle,
            crate::commands::library_commands::favorites_list_ids,
            crate::commands::library_commands::favorites_list,
            crate::commands::library_commands::library_list_artists,
            crate::commands::library_commands::library_get_artist_detail,
            crate::commands::library_commands::library_list_albums,
            crate::commands::library_commands::library_get_album_detail,
            crate::commands::library_commands::search_global,
            crate::commands::playlist_commands::playlist_create,
            crate::commands::playlist_commands::playlist_list,
            crate::commands::playlist_commands::playlist_get,
            crate::commands::playlist_commands::playlist_rename,
            crate::commands::playlist_commands::playlist_pick_cover_image,
            crate::commands::playlist_commands::playlist_customize,
            crate::commands::playlist_commands::playlist_delete,
            crate::commands::playlist_commands::playlist_add_tracks,
            crate::commands::playlist_commands::playlist_remove_track,
            crate::commands::playlist_commands::playlist_reorder_tracks,
            crate::commands::playlist_commands::playlist_reorder_playlists,
            crate::commands::playlist_commands::playlist_get_tracks,
            crate::commands::playlist_commands::playlist_get_track_membership,
            crate::commands::playlist_commands::playlist_get_most_played,
            crate::commands::playlist_commands::playlist_set_most_played_cover,
            crate::commands::playback_commands::playback_pick_file,
            crate::commands::playback_commands::playback_load,
            crate::commands::playback_commands::playback_play,
            crate::commands::playback_commands::playback_pause,
            crate::commands::playback_commands::playback_resume,
            crate::commands::playback_commands::playback_stop,
            crate::commands::playback_commands::playback_seek,
            crate::commands::playback_commands::playback_set_volume,
            crate::commands::playback_commands::playback_set_mute,
            crate::commands::playback_commands::playback_get_state,
            crate::commands::playback_commands::playback_next,
            crate::commands::playback_commands::playback_previous,
            crate::commands::playback_commands::playback_set_repeat,
            crate::commands::playback_commands::playback_toggle_shuffle,
            crate::commands::playback_commands::playback_get_queue,
            crate::commands::playback_commands::playback_play_next,
            crate::commands::playback_commands::playback_add_to_queue,
            crate::commands::playback_commands::playback_remove_from_queue,
            crate::commands::playback_commands::playback_clear_upcoming,
            crate::commands::playback_commands::playback_play_queued_track,
            crate::commands::audio_commands::audio_get_engine_state,
            crate::commands::audio_commands::audio_update_processing,
            crate::commands::audio_commands::audio_reset_eq,
            crate::commands::audio_commands::audio_reset_enhancements,
            crate::commands::audio_commands::audio_get_visualizer_data,
            crate::commands::audio_commands::audio_list_output_devices,
            crate::commands::audio_commands::audio_set_output_device,
            crate::commands::air_commands::air_get_status,
            crate::commands::air_commands::air_get_diagnostics,
            crate::commands::air_commands::air_update_settings,
            crate::commands::air_commands::air_set_webcam_status,
            crate::commands::air_commands::air_process_webcam_landmarks,
            crate::commands::air_commands::air_set_detection_active,
            crate::commands::air_commands::air_reset_gesture_feedback,
            crate::commands::air_commands::air_start_phone_pairing,
            crate::commands::air_commands::air_disconnect_phone,
            crate::commands::air_commands::air_forget_paired_phone,
        ])
        .build(tauri::generate_context!())
        .expect("error while building AURELIS application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.shutdown();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AppSettings;

    #[test]
    fn lifecycle_initialize_persists_settings_and_shuts_down_cleanly() {
        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_lifecycle_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        {
            let paths = AppPaths::from_root_and_create(root.clone()).expect("paths");
            init_logging(&paths.logs_dir).expect("logging");
            let state = AppState::initialize(paths, None).expect("initialize");

            let updated = AppSettings {
                default_volume: 0.65,
                muted: true,
                ..AppSettings::default()
            };
            state
                .settings_service
                .update_settings(updated)
                .expect("update settings");
            state.shutdown();
        }

        {
            let paths = AppPaths::from_root_and_create(root.clone()).expect("paths 2");
            let state2 = AppState::initialize(paths, None).expect("re-initialize");
            let loaded = state2
                .settings_service
                .get_settings()
                .expect("get persisted settings");
            assert!((loaded.default_volume - 0.65).abs() < 1e-6);
            assert!(loaded.muted);

            let pb = state2.playback_service.get_state().expect("playback state");
            assert!((pb.volume - 0.65).abs() < 1e-6);
            assert!(pb.muted);
            state2.shutdown();
        }

        assert!(root.join("logs").join("aurelis.log").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn library_track_can_be_played_through_audio_engine() {
        use crate::audio::decoder::tests::write_test_mp3;
        use crate::audio::output::tests::SimulatedOutput;
        use crate::audio::AudioEngine;
        use crate::domain::{ImportAction, ImportDecision, PlaybackStatus};
        use crate::library::artwork::ArtworkCache;
        use crate::library::repository::LibraryRepository;
        use crate::library::scanner::run_scan;
        use std::sync::atomic::AtomicBool;

        let mut root = std::env::temp_dir();
        root.push(format!("aurelis_lib_play_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let music_dir = root.join("music");
        std::fs::create_dir_all(&music_dir).unwrap();
        let mp3_path = music_dir.join("Playable Track.mp3");
        write_test_mp3(&mp3_path, 30);

        let paths = AppPaths::from_root_and_create(root.clone()).unwrap();
        let db = Database::open(&paths.db_path).unwrap();
        let repo = LibraryRepository::new(db);
        let cache = ArtworkCache::new(paths.artwork_cache_dir);
        let folder = repo.register_folder(&music_dir).unwrap();

        let summary = run_scan(vec![folder], &repo, &cache, &AtomicBool::new(false), None);
        assert_eq!(summary.candidates.len(), 1);
        repo.commit_import(
            &summary.candidates,
            &[ImportDecision {
                candidate_id: summary.candidates[0].candidate_id.clone(),
                action: ImportAction::Import,
                title_override: None,
            }],
        )
        .unwrap();

        let tracks = repo.list_tracks().unwrap();
        assert_eq!(tracks.len(), 1);

        let engine = AudioEngine::with_output_factory(
            Box::new(|volume, muted| {
                let (out, prod) = SimulatedOutput::new(44_100, 2, volume, muted);
                Ok((Box::new(out), prod))
            }),
            None,
        );

        let loaded = engine
            .load(std::path::PathBuf::from(&tracks[0].file_path))
            .expect("load library track");
        assert_eq!(loaded.status, PlaybackStatus::Loaded);

        let playing = engine.play().expect("play library track");
        assert_eq!(playing.status, PlaybackStatus::Playing);

        drop(engine);
        let _ = std::fs::remove_dir_all(&root);
    }
}
