use serde::{Deserialize, Serialize};

/// Basic application identity and runtime status returned to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub platform: &'static str,
    pub milestone: &'static str,
}

/// Resolved local application-data directory paths exposed for diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPathsInfo {
    pub data_dir: String,
    pub artwork_cache_dir: String,
    pub logs_dir: String,
    pub database_path: String,
}

pub const EQ_BAND_FREQUENCIES_HZ: [u32; 10] =
    [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/// Persisted equalizer and real-time audio enhancement settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioProcessingSettings {
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands_db: Vec<f32>,
    pub preamp_db: f32,
    pub bass_boost_db: f32,
    pub soft_limiter_enabled: bool,
    pub output_device_name: Option<String>,
}

/// Real-time audio waveform and spectrum data for the visualizer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioVisualizerData {
    pub waveform: Vec<f32>,
    pub spectrum: Vec<f32>,
    pub is_playing: bool,
}

impl Default for AudioProcessingSettings {
    fn default() -> Self {
        Self {
            eq_enabled: false,
            eq_preset: "Flat".to_string(),
            eq_bands_db: vec![0.0; EQ_BAND_FREQUENCIES_HZ.len()],
            preamp_db: 0.0,
            bass_boost_db: 0.0,
            soft_limiter_enabled: true,
            output_device_name: None,
        }
    }
}

/// Persisted preferences and onboarding state for AURELIS AIR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AirSettings {
    pub enabled: bool,
    pub camera_mode: String,
    pub onboarding_completed: bool,
    pub onboarding_skipped: bool,
    pub sensitivity: f32,
    pub cooldown_ms: u32,
    pub preview_visible: bool,
    pub preferred_webcam_id: Option<String>,
    pub neutral_y: f32,
    pub volume_span: f32,
    pub calibrated: bool,
    pub activation_shortcut: String,
}

impl Default for AirSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            camera_mode: "webcam".to_string(),
            onboarding_completed: false,
            onboarding_skipped: false,
            sensitivity: 0.60,
            cooldown_ms: 900,
            preview_visible: true,
            preferred_webcam_id: None,
            neutral_y: 0.52,
            volume_span: 0.32,
            calibrated: false,
            activation_shortcut: "LeftControl".to_string(),
        }
    }
}

/// Configurable global playback shortcuts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalControlsSettings {
    pub enabled: bool,
    pub play_pause: String,
    pub next_track: String,
    pub prev_track: String,
    pub volume_up: String,
    pub volume_down: String,
    pub mute: String,
}

impl Default for GlobalControlsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            play_pause: "MediaPlayPause".to_string(),
            next_track: "MediaNextTrack".to_string(),
            prev_track: "MediaPrevTrack".to_string(),
            volume_up: "VolumeUp".to_string(),
            volume_down: "VolumeDown".to_string(),
            mute: "VolumeMute".to_string(),
        }
    }
}

/// Typed persistent application settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub display_name: Option<String>,
    pub default_volume: f32,
    pub muted: bool,
    pub resume_on_startup: bool,
    pub scan_on_startup: bool,
    pub reduced_motion: bool,
    pub audio_processing: AudioProcessingSettings,
    pub air: AirSettings,
    pub global_controls: GlobalControlsSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            display_name: None,
            default_volume: 0.85,
            muted: false,
            resume_on_startup: false,
            scan_on_startup: false,
            reduced_motion: false,
            audio_processing: AudioProcessingSettings::default(),
            air: AirSettings::default(),
            global_controls: GlobalControlsSettings::default(),
        }
    }
}

/// A user-selected local music folder registered in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolder {
    pub id: String,
    pub path: String,
    pub name: String,
    pub added_at: String,
    pub last_scanned_at: Option<String>,
}

/// Track summary returned to the frontend library list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSummary {
    pub id: String,
    pub folder_id: Option<String>,
    pub file_path: String,
    pub file_name: String,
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
    pub file_size: u64,
    pub artwork_hash: Option<String>,
    pub available: bool,
    pub date_added: String,
}

/// Track summary with aggregated local play count for Popular Tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopularTrackSummary {
    pub track: TrackSummary,
    pub play_count: u64,
}

/// A newly discovered audio file awaiting user confirmation in Import Review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidate {
    pub candidate_id: String,
    pub folder_id: Option<String>,
    pub file_path: String,
    pub file_name: String,
    pub file_size: u64,
    pub modified_ms: i64,
    pub format: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub release_year: Option<u32>,
    pub duration_ms: Option<u64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub artwork_hash: Option<String>,
    pub possible_duplicate_of: Option<String>,
    pub duplicate_reason: Option<String>,
}

/// User decision submitted from the Import Review screen.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDecision {
    pub candidate_id: String,
    pub action: ImportAction,
    pub title_override: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportAction {
    Import,
    Skip,
    ReplaceExisting,
}

/// Progress event emitted during background folder scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub scan_id: String,
    pub discovered: usize,
    pub processed: usize,
    pub errors: usize,
    pub current_folder: String,
}

/// Final summary emitted when a background scan completes or is cancelled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub scan_id: String,
    pub cancelled: bool,
    pub discovered: usize,
    pub unchanged: usize,
    pub updated: usize,
    pub marked_missing: usize,
    pub error_count: usize,
    pub candidates: Vec<ImportCandidate>,
}

/// Repeat mode for active playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RepeatMode {
    #[default]
    Off,
    Queue,
    Track,
}

/// High-level playback state exposed to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    Stopped,
    Loaded,
    Playing,
    Paused,
    Completed,
    Error,
}

/// Public snapshot of the current audio engine state.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub status: PlaybackStatus,
    pub current_track: Option<TrackSummary>,
    pub current_track_id: Option<String>,
    pub file_name: Option<String>,
    pub file_path: Option<String>,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub queue: Vec<String>,
    pub queue_index: Option<usize>,
    pub error_message: Option<String>,
}

/// Event payload emitted when tracked library availability or membership changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryChangedPayload {
    pub missing_track_ids: Vec<String>,
    pub restored_track_ids: Vec<String>,
    pub reason: String,
}

/// Failure detail when deleting an individual track's file from disk fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDeleteFailure {
    pub track_id: String,
    pub title: String,
    pub file_path: String,
    pub error: String,
}

/// Result summary for single or bulk permanent track deletion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteTracksResult {
    pub deleted_ids: Vec<String>,
    pub failed: Vec<TrackDeleteFailure>,
}

/// Summary metadata for a user-created custom playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub sort_order: i64,
    pub artwork_path: Option<String>,
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub artwork_hashes: Vec<String>,
}

/// Ordered track membership entry inside a custom playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTrackEntry {
    pub playlist_id: String,
    pub position: usize,
    pub added_at: String,
    pub track: TrackSummary,
}

/// Owning custom playlist descriptor for exclusive membership checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackPlaylistMembership {
    pub track_id: String,
    pub playlist_id: String,
    pub playlist_name: String,
}

/// Validated image file selected for playlist cover preview prior to saving.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistCoverSelection {
    pub source_path: String,
    pub preview_data_url: String,
}

/// Dynamically generated read-only Smart Playlist based on local listening data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartPlaylistSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub artwork_path: Option<String>,
    pub tracks: Vec<PopularTrackSummary>,
}

/// Ordered upcoming queue view derived from the active playback controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackQueueState {
    pub current_track: Option<TrackSummary>,
    pub upcoming_tracks: Vec<TrackSummary>,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub total_tracks: usize,
}

/// Normalized local artist summary aggregated from indexed tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub artist_key: String,
    pub name: String,
    pub album_count: usize,
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub artwork_hash: Option<String>,
}

/// Full artist profile with albums and tracks derived from local SQLite metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub artist: ArtistSummary,
    pub albums: Vec<AlbumSummary>,
    pub tracks: Vec<TrackSummary>,
}

/// Normalized local album summary aggregated from indexed tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub album_key: String,
    pub title: String,
    pub artist: String,
    pub artist_key: String,
    pub release_year: Option<u32>,
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub artwork_hash: Option<String>,
}

/// Full album detail with ordered track listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: AlbumSummary,
    pub tracks: Vec<TrackSummary>,
}

/// Categorized local search results across tracks, artists, albums, playlists, and favorites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSearchResults {
    pub query: String,
    pub tracks: Vec<TrackSummary>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
    pub playlists: Vec<PlaylistSummary>,
    pub favorites: Vec<TrackSummary>,
}

/// Named equalizer preset curve.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EqPreset {
    pub name: String,
    pub bands_db: Vec<f32>,
}

/// Available CPAL audio output device summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub is_selected: bool,
}

/// Complete audio processing and backend capability snapshot for the EQ/Enhancements dock.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioEngineState {
    pub settings: AudioProcessingSettings,
    pub band_frequencies_hz: Vec<u32>,
    pub presets: Vec<EqPreset>,
    pub output_devices: Vec<AudioOutputDeviceInfo>,
    pub active_output_device: Option<String>,
    pub output_fallback_notice: Option<String>,
    pub loudness_normalization_available: bool,
    pub loudness_normalization_note: String,
}

/// Persisted paired phone device summary (never exposes raw secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirPairedDeviceInfo {
    pub device_id: String,
    pub device_name: String,
    pub created_at: String,
    pub last_seen_at: String,
    pub is_connected: bool,
}

/// Active local HTTPS/TLS QR pairing payload for Phone Camera mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirPairingSessionInfo {
    pub pairing_url: String,
    pub ca_cert_url: String,
    pub qr_svg: String,
    pub pairing_code_hint: String,
    pub expires_in_secs: u64,
    pub cert_fingerprint: String,
    pub lan_ip: String,
    pub https_port: u16,
}

/// Live runtime status snapshot for AURELIS AIR surfaced to Settings & Topbar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirRuntimeStatus {
    pub settings: AirSettings,
    pub active: bool,
    pub active_mode: String,
    pub camera_status: String,
    pub camera_error: Option<String>,
    pub hand_detected: bool,
    pub recognizer_state: String,
    pub last_gesture: Option<String>,
    pub last_gesture_label: Option<String>,
    pub paired_device: Option<AirPairedDeviceInfo>,
    pub phone_connected: bool,
    pub pairing_session: Option<AirPairingSessionInfo>,
    pub inference_fps: f32,
    pub detection_active: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            current_track: None,
            current_track_id: None,
            file_name: None,
            file_path: None,
            position_ms: 0,
            duration_ms: None,
            volume: 0.85,
            muted: false,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            sample_rate: None,
            channels: None,
            queue: Vec::new(),
            queue_index: None,
            error_message: None,
        }
    }
}
