use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(test)]
use crate::audio::worker::OutputFactory;
use crate::audio::{AudioEngine, StateChangeCallback};
use crate::domain::{
    AudioProcessingSettings, PlaybackQueueState, PlaybackSnapshot, PlaybackStatus, RepeatMode,
    TrackSummary,
};
use crate::errors::AppError;

const PREVIOUS_RESTART_THRESHOLD_MS: u64 = 3_000;

#[derive(Debug, Clone)]
pub struct ContextTrack {
    pub id: String,
    pub file_path: String,
    pub summary: Option<TrackSummary>,
}

impl From<(String, String)> for ContextTrack {
    fn from((id, file_path): (String, String)) -> Self {
        Self {
            id,
            file_path,
            summary: None,
        }
    }
}

impl From<TrackSummary> for ContextTrack {
    fn from(t: TrackSummary) -> Self {
        Self {
            id: t.id.clone(),
            file_path: t.file_path.clone(),
            summary: Some(t),
        }
    }
}

#[derive(Debug, Default)]
struct PlaybackContext {
    tracks: Vec<ContextTrack>,
    current_index: Option<usize>,
    shuffle: bool,
    shuffled_indices: Vec<usize>,
    shuffle_cursor: usize,
    repeat_mode: RepeatMode,
}

/// Coordinates playback commands, active track context, and repeat behavior.
pub struct PlaybackController {
    engine: AudioEngine,
    context: Mutex<PlaybackContext>,
    completion_guard: Mutex<()>,
}

impl PlaybackController {
    pub fn new(on_state_change: Option<StateChangeCallback>) -> Self {
        Self::new_with_processing(AudioProcessingSettings::default(), on_state_change)
    }

    pub fn new_with_processing(
        initial_processing: AudioProcessingSettings,
        on_state_change: Option<StateChangeCallback>,
    ) -> Self {
        Self {
            engine: AudioEngine::new_with_processing(initial_processing, on_state_change),
            context: Mutex::new(PlaybackContext::default()),
            completion_guard: Mutex::new(()),
        }
    }

    pub fn set_processing(&self, settings: AudioProcessingSettings) -> Result<(), AppError> {
        self.engine.set_processing(settings)
    }

    pub fn set_output_device(
        &self,
        device_name: Option<String>,
    ) -> Result<(Option<String>, Option<String>), AppError> {
        self.engine.set_output_device(device_name)
    }

    pub fn audio_output_meta(&self) -> (Option<String>, Option<String>) {
        self.engine.audio_output_meta()
    }

    pub fn get_visualizer_data(&self) -> (Vec<f32>, bool) {
        self.engine.get_visualizer_data()
    }

    #[cfg(test)]
    pub fn with_output_factory(
        output_factory: OutputFactory,
        on_state_change: Option<StateChangeCallback>,
    ) -> Self {
        Self {
            engine: AudioEngine::with_output_factory(output_factory, on_state_change),
            context: Mutex::new(PlaybackContext::default()),
            completion_guard: Mutex::new(()),
        }
    }

    pub fn enrich_snapshot(&self, mut snap: PlaybackSnapshot) -> PlaybackSnapshot {
        if let Ok(ctx) = self.context.lock() {
            snap.repeat_mode = ctx.repeat_mode;
            snap.shuffle = ctx.shuffle;
            snap.queue = ctx.tracks.iter().map(|t| t.id.clone()).collect();
            snap.queue_index = ctx.current_index;
            if let Some(idx) = ctx.current_index {
                if let Some(ct) = ctx.tracks.get(idx) {
                    snap.current_track_id = Some(ct.id.clone());
                    snap.current_track = ct.summary.clone();
                    if snap.duration_ms.is_none() {
                        snap.duration_ms = ct.summary.as_ref().and_then(|s| s.duration_ms);
                    }
                }
            }
        }
        snap
    }

    pub fn load(&self, path: String) -> Result<PlaybackSnapshot, AppError> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput(
                "File path must not be empty.".into(),
            ));
        }
        let snap = self.engine.load(PathBuf::from(trimmed))?;
        Ok(self.enrich_snapshot(snap))
    }

    /// Sets the active playback context and immediately loads and plays `target_track_id`.
    pub fn play_in_context<T: Into<ContextTrack>>(
        &self,
        tracks: Vec<T>,
        target_track_id: &str,
    ) -> Result<PlaybackSnapshot, AppError> {
        let ctx_tracks: Vec<ContextTrack> = tracks.into_iter().map(Into::into).collect();
        let idx = ctx_tracks
            .iter()
            .position(|t| t.id == target_track_id)
            .ok_or_else(|| AppError::FileNotFound("Target track not found in context.".into()))?;

        let target_path = ctx_tracks[idx].file_path.clone();
        {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            ctx.tracks = ctx_tracks;
            ctx.current_index = Some(idx);
            if ctx.shuffle && !ctx.tracks.is_empty() {
                let mut indices: Vec<usize> = (0..ctx.tracks.len()).collect();
                indices.retain(|&i| i != idx);
                let mut seed = (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(42)
                    ^ 0x9E3779B97F4A7C15) as u64;
                for i in (1..indices.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let j = (seed >> 33) as usize % (i + 1);
                    indices.swap(i, j);
                }
                indices.insert(0, idx);
                ctx.shuffled_indices = indices;
                ctx.shuffle_cursor = 0;
            } else {
                ctx.shuffled_indices.clear();
                ctx.shuffle_cursor = 0;
            }
        }

        self.engine.load(PathBuf::from(target_path))?;
        let snap = self.engine.play()?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn play(&self) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.play()?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn pause(&self) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.pause()?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn resume(&self) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.resume()?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn stop(&self) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.stop()?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn seek(&self, position_ms: u64) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.seek(position_ms)?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn set_volume(&self, volume: f32) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.set_volume(volume)?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn set_mute(&self, muted: bool) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.set_mute(muted)?;
        Ok(self.enrich_snapshot(snap))
    }

    pub fn set_repeat_mode(&self, mode: RepeatMode) -> Result<PlaybackSnapshot, AppError> {
        {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            ctx.repeat_mode = mode;
        }
        self.get_state()
    }

    pub fn toggle_shuffle(&self) -> Result<PlaybackSnapshot, AppError> {
        {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            ctx.shuffle = !ctx.shuffle;
            if ctx.shuffle && !ctx.tracks.is_empty() {
                let cur = ctx.current_index.unwrap_or(0);
                let mut indices: Vec<usize> = (0..ctx.tracks.len()).collect();
                indices.retain(|&i| i != cur);
                let mut seed = (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(42)
                    ^ 0x9E3779B97F4A7C15) as u64;
                for i in (1..indices.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let j = (seed >> 33) as usize % (i + 1);
                    indices.swap(i, j);
                }
                indices.insert(0, cur);
                ctx.shuffled_indices = indices;
                ctx.shuffle_cursor = 0;
            } else {
                ctx.shuffled_indices.clear();
                ctx.shuffle_cursor = 0;
            }
        }
        self.get_state()
    }

    /// Advances to the next track in the active context, respecting `RepeatMode` and `Shuffle`.
    /// Returns `(started_track_id_if_changed, snapshot)`.
    pub fn next(&self) -> Result<(Option<String>, PlaybackSnapshot), AppError> {
        let next_target = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            if ctx.tracks.is_empty() {
                return Err(AppError::InvalidInput(
                    "No tracks in playback context.".into(),
                ));
            }

            if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                if ctx.shuffle_cursor + 1 < ctx.shuffled_indices.len() {
                    ctx.shuffle_cursor += 1;
                    let next_idx = ctx.shuffled_indices[ctx.shuffle_cursor];
                    ctx.current_index = Some(next_idx);
                    Some((
                        ctx.tracks[next_idx].id.clone(),
                        ctx.tracks[next_idx].file_path.clone(),
                    ))
                } else if ctx.repeat_mode == RepeatMode::Queue {
                    ctx.shuffle_cursor = 0;
                    let next_idx = ctx.shuffled_indices[0];
                    ctx.current_index = Some(next_idx);
                    Some((
                        ctx.tracks[next_idx].id.clone(),
                        ctx.tracks[next_idx].file_path.clone(),
                    ))
                } else {
                    None
                }
            } else {
                let cur = ctx.current_index.unwrap_or(0);
                if cur + 1 < ctx.tracks.len() {
                    ctx.current_index = Some(cur + 1);
                    Some((
                        ctx.tracks[cur + 1].id.clone(),
                        ctx.tracks[cur + 1].file_path.clone(),
                    ))
                } else if ctx.repeat_mode == RepeatMode::Queue {
                    ctx.current_index = Some(0);
                    Some((ctx.tracks[0].id.clone(), ctx.tracks[0].file_path.clone()))
                } else {
                    None
                }
            }
        };

        match next_target {
            Some((track_id, path)) => {
                self.engine.load(PathBuf::from(path))?;
                let snap = self.engine.play()?;
                Ok((Some(track_id), self.enrich_snapshot(snap)))
            }
            None => {
                let snap = self.engine.stop()?;
                Ok((None, self.enrich_snapshot(snap)))
            }
        }
    }

    /// Moves to the previous track, or restarts the current track if past `3s`.
    pub fn previous(&self) -> Result<(Option<String>, PlaybackSnapshot), AppError> {
        let current_pos = self.engine.get_state()?.position_ms;
        if current_pos > PREVIOUS_RESTART_THRESHOLD_MS {
            let snap = self.engine.seek(0)?;
            return Ok((None, self.enrich_snapshot(snap)));
        }

        let prev_target = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            if ctx.tracks.is_empty() {
                return Err(AppError::InvalidInput(
                    "No tracks in playback context.".into(),
                ));
            }

            if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                if ctx.shuffle_cursor > 0 {
                    ctx.shuffle_cursor -= 1;
                    let prev_idx = ctx.shuffled_indices[ctx.shuffle_cursor];
                    ctx.current_index = Some(prev_idx);
                    Some((
                        ctx.tracks[prev_idx].id.clone(),
                        ctx.tracks[prev_idx].file_path.clone(),
                    ))
                } else if ctx.repeat_mode == RepeatMode::Queue {
                    ctx.shuffle_cursor = ctx.shuffled_indices.len() - 1;
                    let prev_idx = ctx.shuffled_indices[ctx.shuffle_cursor];
                    ctx.current_index = Some(prev_idx);
                    Some((
                        ctx.tracks[prev_idx].id.clone(),
                        ctx.tracks[prev_idx].file_path.clone(),
                    ))
                } else {
                    None
                }
            } else {
                let cur = ctx.current_index.unwrap_or(0);
                if cur > 0 {
                    ctx.current_index = Some(cur - 1);
                    Some((
                        ctx.tracks[cur - 1].id.clone(),
                        ctx.tracks[cur - 1].file_path.clone(),
                    ))
                } else if ctx.repeat_mode == RepeatMode::Queue {
                    let last = ctx.tracks.len() - 1;
                    ctx.current_index = Some(last);
                    Some((
                        ctx.tracks[last].id.clone(),
                        ctx.tracks[last].file_path.clone(),
                    ))
                } else {
                    None
                }
            }
        };

        match prev_target {
            Some((track_id, path)) => {
                self.engine.load(PathBuf::from(path))?;
                let snap = self.engine.play()?;
                Ok((Some(track_id), self.enrich_snapshot(snap)))
            }
            None => {
                let snap = self.engine.seek(0)?;
                if snap.status != PlaybackStatus::Playing {
                    let played = self.engine.play()?;
                    return Ok((None, self.enrich_snapshot(played)));
                }
                Ok((None, self.enrich_snapshot(snap)))
            }
        }
    }

    /// Handles automatic progression when the audio worker emits `PlaybackStatus::Completed`.
    ///
    /// Serialized by `completion_guard` and verified against current engine status so
    /// duplicate EOF notifications cannot trigger multiple restarts or skip tracks.
    pub fn handle_track_completed(&self) -> Result<Option<String>, AppError> {
        let _guard = self
            .completion_guard
            .lock()
            .map_err(|_| AppError::Internal("Playback completion lock poisoned.".into()))?;

        if self.engine.get_state()?.status != PlaybackStatus::Completed {
            return Ok(None);
        }

        let (repeat_mode, has_next_off) = {
            let ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            let has_next = if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                ctx.shuffle_cursor + 1 < ctx.shuffled_indices.len()
            } else {
                ctx.current_index.is_some_and(|i| i + 1 < ctx.tracks.len())
            };
            (ctx.repeat_mode, has_next)
        };

        match repeat_mode {
            RepeatMode::Track => {
                let snap = self.engine.restart()?;
                Ok(self.enrich_snapshot(snap).current_track_id)
            }
            RepeatMode::Queue => {
                let (started, _) = self.next()?;
                Ok(started)
            }
            RepeatMode::Off => {
                if has_next_off {
                    let (started, _) = self.next()?;
                    Ok(started)
                } else {
                    Ok(None)
                }
            }
        }
    }

    pub fn get_state(&self) -> Result<PlaybackSnapshot, AppError> {
        let snap = self.engine.get_state()?;
        Ok(self.enrich_snapshot(snap))
    }

    /// Unloads the audio engine immediately if the currently loaded track is in `track_ids`,
    /// releasing file handles before on-disk deletion without disturbing unrelated playback.
    pub fn unload_if_active(
        &self,
        track_ids: &[String],
    ) -> Result<Option<PlaybackSnapshot>, AppError> {
        let id_set: std::collections::HashSet<&str> =
            track_ids.iter().map(String::as_str).collect();
        let is_active = {
            let ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            ctx.current_index
                .and_then(|idx| ctx.tracks.get(idx))
                .is_some_and(|t| id_set.contains(t.id.as_str()))
        };
        if !is_active {
            return Ok(None);
        }
        self.reconcile_missing_tracks(track_ids)
    }

    /// Reconciles the playback queue and active track when files disappear from disk.
    ///
    /// - If unrelated queued tracks disappear, they are pruned without interrupting playback
    ///   or resetting the current track's position.
    /// - If the currently loaded/playing track disappears, playback is safely unloaded.
    pub fn reconcile_missing_tracks(
        &self,
        missing_ids: &[String],
    ) -> Result<Option<PlaybackSnapshot>, AppError> {
        let engine_snap = self.engine.get_state()?;
        let missing_set: std::collections::HashSet<&str> =
            missing_ids.iter().map(String::as_str).collect();

        let (active_missing, queue_changed) = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            let active_id = ctx
                .current_index
                .and_then(|idx| ctx.tracks.get(idx))
                .map(|t| t.id.clone());

            let active_file_missing = engine_snap
                .file_path
                .as_deref()
                .is_some_and(|p| !std::path::Path::new(p).is_file());
            let active_in_missing = active_id
                .as_deref()
                .is_some_and(|id| missing_set.contains(id));
            let active_missing = active_in_missing || active_file_missing;

            let old_len = ctx.tracks.len();
            if old_len == 0 {
                (active_missing, false)
            } else {
                let mut new_tracks = Vec::with_capacity(old_len);
                let mut index_map: Vec<Option<usize>> = vec![None; old_len];

                for (old_idx, track) in ctx.tracks.iter().enumerate() {
                    if !missing_set.contains(track.id.as_str()) {
                        let new_idx = new_tracks.len();
                        index_map[old_idx] = Some(new_idx);
                        new_tracks.push(track.clone());
                    }
                }

                let changed = new_tracks.len() != old_len;
                if changed {
                    if active_missing {
                        ctx.current_index = None;
                        ctx.shuffled_indices.clear();
                        ctx.shuffle_cursor = 0;
                    } else {
                        ctx.current_index = ctx
                            .current_index
                            .and_then(|old| index_map.get(old).copied().flatten());

                        if !ctx.shuffled_indices.is_empty() {
                            let old_cursor = ctx.shuffle_cursor;
                            let mut new_shuffled = Vec::with_capacity(new_tracks.len());
                            let mut new_cursor = 0;
                            for (pos, &old_idx) in ctx.shuffled_indices.iter().enumerate() {
                                if let Some(new_idx) = index_map.get(old_idx).copied().flatten() {
                                    if pos <= old_cursor {
                                        new_cursor = new_shuffled.len();
                                    }
                                    new_shuffled.push(new_idx);
                                }
                            }
                            ctx.shuffled_indices = new_shuffled;
                            ctx.shuffle_cursor = new_cursor;
                        }
                    }
                    ctx.tracks = new_tracks;
                }

                (active_missing, changed)
            }
        };

        if active_missing {
            let snap = self.engine.unload(Some(
                "Playback stopped because the active audio file was moved or deleted.".into(),
            ))?;
            return Ok(Some(self.enrich_snapshot(snap)));
        }

        if queue_changed {
            return Ok(Some(self.get_state()?));
        }

        Ok(None)
    }

    /// Returns the currently active track and upcoming queue in actual playback order.
    pub fn get_queue_state(&self) -> Result<PlaybackQueueState, AppError> {
        let ctx = self
            .context
            .lock()
            .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
        Ok(build_queue_state(&ctx))
    }

    /// Inserts or moves a track to play immediately after the active track without interrupting playback.
    pub fn play_next<T: Into<ContextTrack>>(
        &self,
        track: T,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        let item: ContextTrack = track.into();
        let queue_state = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            if let Some(cur) = ctx.current_index {
                let active_id = ctx.tracks.get(cur).map(|t| t.id.as_str()).unwrap_or("");
                if active_id != item.id {
                    if let Some(existing_pos) = ctx
                        .tracks
                        .iter()
                        .enumerate()
                        .position(|(i, t)| i != cur && t.id == item.id)
                    {
                        remove_index_from_context(&mut ctx, existing_pos);
                    }
                    let new_cur = ctx.current_index.unwrap_or(0);
                    let insert_idx = (new_cur + 1).min(ctx.tracks.len());
                    ctx.tracks.insert(insert_idx, item);

                    for idx_ref in &mut ctx.shuffled_indices {
                        if *idx_ref >= insert_idx {
                            *idx_ref += 1;
                        }
                    }
                    if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                        let insert_cursor =
                            (ctx.shuffle_cursor + 1).min(ctx.shuffled_indices.len());
                        ctx.shuffled_indices.insert(insert_cursor, insert_idx);
                    }
                }
            } else {
                ctx.tracks.retain(|t| t.id != item.id);
                ctx.tracks.insert(0, item);
                ctx.shuffled_indices.clear();
                ctx.shuffle_cursor = 0;
            }
            build_queue_state(&ctx)
        };

        let snap = self.get_state()?;
        Ok((snap, queue_state))
    }

    /// Appends a track to the end of the upcoming queue unless already queued.
    pub fn add_to_queue<T: Into<ContextTrack>>(
        &self,
        track: T,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        let item: ContextTrack = track.into();
        let queue_state = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            let already_present = ctx.tracks.iter().any(|t| t.id == item.id);
            if !already_present {
                let new_idx = ctx.tracks.len();
                ctx.tracks.push(item);
                if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                    ctx.shuffled_indices.push(new_idx);
                }
            }
            build_queue_state(&ctx)
        };

        let snap = self.get_state()?;
        Ok((snap, queue_state))
    }

    /// Removes an upcoming occurrence of `track_id` from the queue without disturbing active playback.
    pub fn remove_from_queue(
        &self,
        track_id: &str,
    ) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        let queue_state = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            let cur = ctx.current_index;
            if let Some(pos) = ctx
                .tracks
                .iter()
                .enumerate()
                .position(|(idx, t)| Some(idx) != cur && t.id == track_id)
            {
                remove_index_from_context(&mut ctx, pos);
            }
            build_queue_state(&ctx)
        };

        let snap = self.get_state()?;
        Ok((snap, queue_state))
    }

    /// Removes all upcoming tracks while keeping the currently active track playing.
    pub fn clear_upcoming(&self) -> Result<(PlaybackSnapshot, PlaybackQueueState), AppError> {
        let queue_state = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;
            if let Some(cur) = ctx.current_index {
                if let Some(active) = ctx.tracks.get(cur).cloned() {
                    ctx.tracks = vec![active];
                    ctx.current_index = Some(0);
                    if ctx.shuffle {
                        ctx.shuffled_indices = vec![0];
                        ctx.shuffle_cursor = 0;
                    } else {
                        ctx.shuffled_indices.clear();
                        ctx.shuffle_cursor = 0;
                    }
                } else {
                    ctx.tracks.clear();
                    ctx.current_index = None;
                    ctx.shuffled_indices.clear();
                    ctx.shuffle_cursor = 0;
                }
            } else {
                ctx.tracks.clear();
                ctx.shuffled_indices.clear();
                ctx.shuffle_cursor = 0;
            }
            build_queue_state(&ctx)
        };

        let snap = self.get_state()?;
        Ok((snap, queue_state))
    }

    /// Jumps playback directly to a track inside the current queue.
    pub fn play_queued_track(
        &self,
        track_id: &str,
    ) -> Result<(Option<String>, PlaybackSnapshot, PlaybackQueueState), AppError> {
        let (target_id, target_path, queue_state) = {
            let mut ctx = self
                .context
                .lock()
                .map_err(|_| AppError::Internal("Playback context lock poisoned.".into()))?;

            let target_idx = ctx
                .tracks
                .iter()
                .position(|t| t.id == track_id)
                .ok_or_else(|| {
                    AppError::InvalidInput("Selected track is no longer in the queue.".into())
                })?;

            ctx.current_index = Some(target_idx);
            if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
                if let Some(pos) = ctx.shuffled_indices.iter().position(|&i| i == target_idx) {
                    ctx.shuffle_cursor = pos;
                } else {
                    ctx.shuffled_indices.push(target_idx);
                    ctx.shuffle_cursor = ctx.shuffled_indices.len() - 1;
                }
            }

            let target = &ctx.tracks[target_idx];
            (
                target.id.clone(),
                target.file_path.clone(),
                build_queue_state(&ctx),
            )
        };

        self.engine.load(PathBuf::from(target_path))?;
        let snap = self.engine.play()?;
        Ok((Some(target_id), self.enrich_snapshot(snap), queue_state))
    }
}

fn context_track_to_summary(ct: &ContextTrack) -> TrackSummary {
    if let Some(summary) = &ct.summary {
        return summary.clone();
    }
    let path = std::path::Path::new(&ct.file_path);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&file_name)
        .to_string();
    TrackSummary {
        id: ct.id.clone(),
        folder_id: None,
        file_path: ct.file_path.clone(),
        file_name,
        title,
        artist: "Unknown Artist".into(),
        album: "Unknown Album".into(),
        album_artist: None,
        track_number: None,
        release_year: None,
        duration_ms: None,
        format: "AUDIO".into(),
        sample_rate: None,
        channels: None,
        file_size: 0,
        artwork_hash: None,
        available: true,
        date_added: String::new(),
    }
}

fn build_queue_state(ctx: &PlaybackContext) -> PlaybackQueueState {
    let current_track = ctx
        .current_index
        .and_then(|idx| ctx.tracks.get(idx))
        .map(context_track_to_summary);

    let mut upcoming_tracks = Vec::new();
    if let Some(cur) = ctx.current_index {
        if ctx.shuffle && !ctx.shuffled_indices.is_empty() {
            for &idx in ctx.shuffled_indices.iter().skip(ctx.shuffle_cursor + 1) {
                if let Some(ct) = ctx.tracks.get(idx) {
                    upcoming_tracks.push(context_track_to_summary(ct));
                }
            }
        } else if cur + 1 < ctx.tracks.len() {
            for ct in ctx.tracks.iter().skip(cur + 1) {
                upcoming_tracks.push(context_track_to_summary(ct));
            }
        }
    } else {
        for ct in &ctx.tracks {
            upcoming_tracks.push(context_track_to_summary(ct));
        }
    }

    PlaybackQueueState {
        current_track,
        upcoming_tracks,
        shuffle: ctx.shuffle,
        repeat_mode: ctx.repeat_mode,
        total_tracks: ctx.tracks.len(),
    }
}

fn remove_index_from_context(ctx: &mut PlaybackContext, remove_idx: usize) {
    if remove_idx >= ctx.tracks.len() {
        return;
    }
    ctx.tracks.remove(remove_idx);
    if let Some(cur) = ctx.current_index {
        if cur > remove_idx {
            ctx.current_index = Some(cur - 1);
        } else if cur == remove_idx {
            ctx.current_index = None;
        }
    }

    if !ctx.shuffled_indices.is_empty() {
        let old_cursor = ctx.shuffle_cursor;
        let mut new_shuffled = Vec::with_capacity(ctx.tracks.len());
        let mut new_cursor = 0;
        for (pos, &idx) in ctx.shuffled_indices.iter().enumerate() {
            if idx == remove_idx {
                continue;
            }
            let adjusted = if idx > remove_idx { idx - 1 } else { idx };
            if pos <= old_cursor {
                new_cursor = new_shuffled.len();
            }
            new_shuffled.push(adjusted);
        }
        ctx.shuffled_indices = new_shuffled;
        ctx.shuffle_cursor = new_cursor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::audio::output::tests::SimulatedOutput;

    fn simulated_controller() -> PlaybackController {
        PlaybackController::with_output_factory(
            Box::new(|volume, muted| {
                let (out, prod) = SimulatedOutput::new(44_100, 2, volume, muted);
                Ok((Box::new(out), prod))
            }),
            None,
        )
    }

    #[test]
    fn previous_next_and_repeat_modes_work_in_context() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_ctrl_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("t1.mp3");
        let p2 = dir.join("t2.mp3");
        write_test_mp3(&p1, 200);
        write_test_mp3(&p2, 200);

        let ctx = vec![
            ("id1".to_string(), p1.display().to_string()),
            ("id2".to_string(), p2.display().to_string()),
        ];

        let ctrl = simulated_controller();
        let snap = ctrl.play_in_context(ctx, "id1").expect("play id1");
        assert_eq!(snap.current_track_id.as_deref(), Some("id1"));
        assert_eq!(snap.status, PlaybackStatus::Playing);

        // Next advances to id2.
        let (started, snap) = ctrl.next().expect("next to id2");
        assert_eq!(started.as_deref(), Some("id2"));
        assert_eq!(snap.current_track_id.as_deref(), Some("id2"));

        // Previous at <=3s returns to id1.
        let (started, snap) = ctrl.previous().expect("prev to id1");
        assert_eq!(started.as_deref(), Some("id1"));
        assert_eq!(snap.current_track_id.as_deref(), Some("id1"));

        // Repeat Queue wraps from id2 -> id1 and id1 -> id2.
        let snap = ctrl
            .set_repeat_mode(RepeatMode::Queue)
            .expect("repeat queue");
        assert_eq!(snap.repeat_mode, RepeatMode::Queue);

        let (started, _) = ctrl.previous().expect("wrap prev id1 -> id2");
        assert_eq!(started.as_deref(), Some("id2"));

        let (started, _) = ctrl.next().expect("wrap next id2 -> id1");
        assert_eq!(started.as_deref(), Some("id1"));

        // Repeat Track keeps id1 on real EOF completion and ignores duplicate calls.
        ctrl.set_repeat_mode(RepeatMode::Track)
            .expect("repeat track");
        wait_for_completed(&ctrl);
        let completed_next = ctrl
            .handle_track_completed()
            .expect("repeat track complete");
        assert_eq!(completed_next.as_deref(), Some("id1"));
        assert!(ctrl.handle_track_completed().expect("dup eof").is_none());

        // Shuffle toggling works and reflects on snapshot.
        let snap_shuf = ctrl.toggle_shuffle().expect("toggle shuffle");
        assert!(snap_shuf.shuffle);
        let snap_noshuf = ctrl.toggle_shuffle().expect("toggle shuffle off");
        assert!(!snap_noshuf.shuffle);

        drop(ctrl);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn wait_for_completed(ctrl: &PlaybackController) {
        let mut completed = false;
        for _ in 0..160 {
            if ctrl.get_state().unwrap().status == PlaybackStatus::Completed {
                completed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        assert!(
            completed,
            "simulated playback should reach Completed on EOF"
        );
    }

    #[test]
    fn repeat_one_all_off_shuffle_single_track_and_duplicate_eof_guard() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_ctrl_repeat_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("r1.mp3");
        let p2 = dir.join("r2.mp3");
        write_test_mp3(&p1, 20);
        write_test_mp3(&p2, 20);

        let ctx = vec![
            ("id1".to_string(), p1.display().to_string()),
            ("id2".to_string(), p2.display().to_string()),
        ];

        let ctrl = simulated_controller();
        ctrl.play_in_context(ctx, "id1").expect("play id1");

        // 1. Repeat One with Shuffle enabled restarts exact current track at 0:00 after seeking near end.
        ctrl.toggle_shuffle().expect("enable shuffle");
        ctrl.set_repeat_mode(RepeatMode::Track)
            .expect("set repeat one");
        let dur = ctrl.get_state().unwrap().duration_ms.unwrap_or(400);
        ctrl.seek(dur.saturating_sub(150)).expect("seek near end");
        wait_for_completed(&ctrl);

        let restarted = ctrl
            .handle_track_completed()
            .expect("repeat one completion");
        assert_eq!(restarted.as_deref(), Some("id1"));
        let snap = ctrl.get_state().unwrap();
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert_eq!(snap.current_track_id.as_deref(), Some("id1"));
        assert!(
            snap.position_ms < 250,
            "restarted track should reset to near 0:00, got {}ms",
            snap.position_ms
        );

        // Duplicate EOF notifications must be ignored cleanly.
        assert!(ctrl
            .handle_track_completed()
            .expect("duplicate eof")
            .is_none());

        // 2. Repeat All advances to next track and wraps from final track back to first.
        ctrl.toggle_shuffle().expect("disable shuffle");
        ctrl.set_repeat_mode(RepeatMode::Queue)
            .expect("set repeat all");
        let (next_id, _) = ctrl.next().expect("advance to id2");
        assert_eq!(next_id.as_deref(), Some("id2"));
        wait_for_completed(&ctrl);
        let wrapped_id = ctrl
            .handle_track_completed()
            .expect("repeat all wrap completion");
        assert_eq!(wrapped_id.as_deref(), Some("id1"));

        // 3. Repeat Off advances from id1 -> id2, then stops cleanly at end of queue.
        ctrl.set_repeat_mode(RepeatMode::Off)
            .expect("set repeat off");
        wait_for_completed(&ctrl);
        let off_next = ctrl.handle_track_completed().expect("repeat off next");
        assert_eq!(off_next.as_deref(), Some("id2"));
        wait_for_completed(&ctrl);
        let off_end = ctrl.handle_track_completed().expect("repeat off end");
        assert!(off_end.is_none());

        drop(ctrl);

        // 4. Single-track queue loops reliably on Repeat One across multiple completions.
        let single_ctrl = simulated_controller();
        single_ctrl
            .play_in_context(vec![("only".to_string(), p1.display().to_string())], "only")
            .expect("play single track");
        single_ctrl
            .set_repeat_mode(RepeatMode::Track)
            .expect("repeat one single");

        for _ in 0..2 {
            wait_for_completed(&single_ctrl);
            let looped = single_ctrl
                .handle_track_completed()
                .expect("single track loop");
            assert_eq!(looped.as_deref(), Some("only"));
            let s = single_ctrl.get_state().unwrap();
            assert_eq!(s.status, PlaybackStatus::Playing);
            assert_eq!(s.current_track_id.as_deref(), Some("only"));
        }

        drop(single_ctrl);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reconcile_missing_tracks_preserves_unrelated_playback_and_unloads_missing_active() {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "aurelis_ctrl_reconcile_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("t1.mp3");
        let p2 = dir.join("t2.mp3");
        write_test_mp3(&p1, 200);
        write_test_mp3(&p2, 200);

        let ctx = vec![
            ("id1".to_string(), p1.display().to_string()),
            ("id2".to_string(), p2.display().to_string()),
        ];

        let ctrl = simulated_controller();
        let snap = ctrl.play_in_context(ctx, "id1").expect("play id1");
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert_eq!(snap.queue, vec!["id1".to_string(), "id2".to_string()]);

        // Delete unrelated track t2 from disk and reconcile.
        std::fs::remove_file(&p2).unwrap();
        let updated = ctrl
            .reconcile_missing_tracks(&["id2".to_string()])
            .expect("reconcile unrelated")
            .expect("queue should update");
        assert_eq!(updated.status, PlaybackStatus::Playing);
        assert_eq!(updated.current_track_id.as_deref(), Some("id1"));
        assert_eq!(updated.queue, vec!["id1".to_string()]);

        // Reconciling a track not in queue changes nothing.
        assert!(ctrl
            .reconcile_missing_tracks(&["nonexistent".to_string()])
            .expect("reconcile unrelated id")
            .is_none());

        // Delete active track t1 and reconcile -> playback unloads safely.
        std::fs::remove_file(&p1).unwrap();
        let unloaded = ctrl
            .reconcile_missing_tracks(&["id1".to_string()])
            .expect("reconcile active")
            .expect("active unload should emit snapshot");
        assert_eq!(unloaded.status, PlaybackStatus::Stopped);
        assert!(unloaded.file_path.is_none());
        assert!(unloaded.queue.is_empty());
        assert!(unloaded.error_message.is_some());

        drop(ctrl);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn queue_management_handles_play_next_remove_clear_and_shuffle_order() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_ctrl_queue_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("1.mp3");
        let p2 = dir.join("2.mp3");
        let p3 = dir.join("3.mp3");
        let p4 = dir.join("4.mp3");
        for p in [&p1, &p2, &p3, &p4] {
            write_test_mp3(p, 150);
        }

        let ctrl = simulated_controller();
        let ctx = vec![
            ("t1".to_string(), p1.display().to_string()),
            ("t2".to_string(), p2.display().to_string()),
            ("t3".to_string(), p3.display().to_string()),
        ];
        ctrl.play_in_context(ctx, "t1").expect("start t1");

        let q0 = ctrl.get_queue_state().expect("queue state");
        assert_eq!(q0.current_track.as_ref().map(|t| t.id.as_str()), Some("t1"));
        assert_eq!(
            q0.upcoming_tracks
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t2", "t3"]
        );

        // Move existing track t3 to Play Next -> order becomes [t3, t2]
        let (_snap, q1) = ctrl
            .play_next(("t3".to_string(), p3.display().to_string()))
            .expect("play_next move");
        assert_eq!(
            q1.upcoming_tracks
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t3", "t2"]
        );

        // Insert external track t4 as Play Next -> order becomes [t4, t3, t2]
        let (_snap, q2) = ctrl
            .play_next(("t4".to_string(), p4.display().to_string()))
            .expect("play_next insert");
        assert_eq!(
            q2.upcoming_tracks
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["t4", "t3", "t2"]
        );

        // Enable shuffle -> upcoming tracks reflect shuffled order
        ctrl.toggle_shuffle().expect("enable shuffle");
        let (_snap, q3) = ctrl
            .play_next(("t2".to_string(), p2.display().to_string()))
            .expect("play_next while shuffled");
        assert_eq!(q3.upcoming_tracks[0].id, "t2");

        // Remove upcoming t3 without interrupting active track t1
        let (snap_rm, q4) = ctrl.remove_from_queue("t3").expect("remove upcoming");
        assert_eq!(snap_rm.status, PlaybackStatus::Playing);
        assert_eq!(snap_rm.current_track_id.as_deref(), Some("t1"));
        assert!(!q4.upcoming_tracks.iter().any(|t| t.id == "t3"));

        // Play queued track directly
        let (started, snap_jump, q5) = ctrl.play_queued_track("t4").expect("play queued");
        assert_eq!(started.as_deref(), Some("t4"));
        assert_eq!(snap_jump.current_track_id.as_deref(), Some("t4"));
        assert_eq!(q5.current_track.as_ref().map(|t| t.id.as_str()), Some("t4"));

        // Clear upcoming while keeping t4 playing
        let (snap_clr, q6) = ctrl.clear_upcoming().expect("clear upcoming");
        assert_eq!(snap_clr.status, PlaybackStatus::Playing);
        assert_eq!(snap_clr.current_track_id.as_deref(), Some("t4"));
        assert!(q6.upcoming_tracks.is_empty());

        drop(ctrl);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
