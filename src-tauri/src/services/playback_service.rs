use crate::audio::StateChangeCallback;
use crate::domain::{AudioProcessingSettings, PlaybackQueueState, PlaybackSnapshot, RepeatMode};
use crate::errors::AppError;
use crate::playback::PlaybackController;

/// Application service coordinating playback use cases.
pub struct PlaybackService {
    controller: PlaybackController,
}

impl PlaybackService {
    pub fn new(on_state_change: Option<StateChangeCallback>) -> Self {
        Self::new_with_processing(AudioProcessingSettings::default(), on_state_change)
    }

    pub fn new_with_processing(
        initial_processing: AudioProcessingSettings,
        on_state_change: Option<StateChangeCallback>,
    ) -> Self {
        Self {
            controller: PlaybackController::new_with_processing(
                initial_processing,
                on_state_change,
            ),
        }
    }

    #[cfg(test)]
    pub fn with_controller(controller: PlaybackController) -> Self {
        Self { controller }
    }

    pub fn set_processing(&self, settings: AudioProcessingSettings) -> Result<(), AppError> {
        self.controller.set_processing(settings)
    }

    pub fn set_output_device(
        &self,
        device_name: Option<String>,
    ) -> Result<(Option<String>, Option<String>), AppError> {
        self.controller.set_output_device(device_name)
    }

    pub fn audio_output_meta(&self) -> (Option<String>, Option<String>) {
        self.controller.audio_output_meta()
    }

    pub fn get_visualizer_data(&self) -> (Vec<f32>, bool) {
        self.controller.get_visualizer_data()
    }

    pub fn load(&self, path: String) -> Result<PlaybackSnapshot, AppError> {
        self.controller.load(path)
    }

    pub fn play_in_context<T: Into<crate::playback::ContextTrack>>(
        &self,
        tracks: Vec<T>,
        target_track_id: &str,
    ) -> Result<PlaybackSnapshot, AppError> {
        self.controller.play_in_context(tracks, target_track_id)
    }

    pub fn toggle_shuffle(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.toggle_shuffle()
    }

    pub fn play(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.play()
    }

    pub fn pause(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.pause()
    }

    pub fn resume(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.resume()
    }

    pub fn stop(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.stop()
    }

    pub fn seek(&self, position_ms: u64) -> Result<PlaybackSnapshot, AppError> {
        self.controller.seek(position_ms)
    }

    pub fn next(&self) -> Result<(Option<String>, PlaybackSnapshot), AppError> {
        self.controller.next()
    }

    pub fn previous(&self) -> Result<(Option<String>, PlaybackSnapshot), AppError> {
        self.controller.previous()
    }

    pub fn set_repeat_mode(&self, mode: RepeatMode) -> Result<PlaybackSnapshot, AppError> {
        self.controller.set_repeat_mode(mode)
    }

    pub fn handle_track_completed(&self) -> Result<Option<String>, AppError> {
        self.controller.handle_track_completed()
    }

    pub fn enrich_snapshot(&self, snap: PlaybackSnapshot) -> PlaybackSnapshot {
        self.controller.enrich_snapshot(snap)
    }

    pub fn set_volume(&self, volume: f32) -> Result<PlaybackSnapshot, AppError> {
        self.controller.set_volume(volume)
    }

    pub fn set_mute(&self, muted: bool) -> Result<PlaybackSnapshot, AppError> {
        self.controller.set_mute(muted)
    }

    pub fn get_state(&self) -> Result<PlaybackSnapshot, AppError> {
        self.controller.get_state()
    }

    pub fn reconcile_missing_tracks(
        &self,
        missing_ids: &[String],
    ) -> Result<Option<PlaybackSnapshot>, AppError> {
        self.controller.reconcile_missing_tracks(missing_ids)
    }

    pub fn unload_if_active(
        &self,
        track_ids: &[String],
    ) -> Result<Option<PlaybackSnapshot>, AppError> {
        self.controller.unload_if_active(track_ids)
    }

    pub fn get_queue_state(&self) -> Result<PlaybackQueueState, AppError> {
        self.controller.get_queue_state()
    }

    pub fn play_next<T: Into<crate::playback::ContextTrack>>(
        &self,
        track: T,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        self.controller.play_next(track)
    }

    pub fn add_to_queue<T: Into<crate::playback::ContextTrack>>(
        &self,
        track: T,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        self.controller.add_to_queue(track)
    }

    pub fn remove_from_queue(
        &self,
        track_id: &str,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        self.controller.remove_from_queue(track_id)
    }

    pub fn clear_upcoming(&self) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        self.controller.clear_upcoming()
    }

    pub fn play_queued_track(
        &self,
        track_id: &str,
    ) -> Result<(Option<String>, PlaybackSnapshot, PlaybackQueueState), AppError> {
        self.controller.play_queued_track(track_id)
    }
}
