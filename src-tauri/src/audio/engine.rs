use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::audio::worker::{run_worker_with_mode, EngineCommand, OutputFactory, WorkerOutputMode};
use crate::domain::{AudioProcessingSettings, PlaybackSnapshot};
use crate::errors::AppError;

const COMMAND_CHANNEL_CAPACITY: usize = 32;

/// Callback invoked when playback state transitions occur.
pub type StateChangeCallback = Arc<dyn Fn(&PlaybackSnapshot) + Send + Sync>;

/// Isolated audio engine facade owning the single dedicated audio worker thread.
pub struct AudioEngine {
    tx: SyncSender<EngineCommand>,
    shared: Arc<Mutex<PlaybackSnapshot>>,
    audio_meta: Arc<Mutex<(Option<String>, Option<String>)>>,
    visualizer_buffer: Arc<Mutex<Vec<f32>>>,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    /// Starts the production audio engine backed by Windows CPAL output.
    pub fn new(on_state_change: Option<StateChangeCallback>) -> Self {
        Self::new_with_processing(AudioProcessingSettings::default(), on_state_change)
    }

    /// Starts the production audio engine with initial DSP & device settings.
    pub fn new_with_processing(
        initial_processing: AudioProcessingSettings,
        on_state_change: Option<StateChangeCallback>,
    ) -> Self {
        let (tx, rx) = sync_channel(COMMAND_CHANNEL_CAPACITY);
        let shared = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let audio_meta = Arc::new(Mutex::new((None, None)));
        let visualizer_buffer = Arc::new(Mutex::new(Vec::new()));
        let worker_shared = Arc::clone(&shared);
        let worker_meta = Arc::clone(&audio_meta);
        let worker_vis = Arc::clone(&visualizer_buffer);

        let handle = std::thread::Builder::new()
            .name("aurelis-audio-worker".into())
            .spawn(move || {
                run_worker_with_mode(
                    rx,
                    worker_shared,
                    WorkerOutputMode::Cpal,
                    initial_processing,
                    worker_meta,
                    worker_vis,
                    on_state_change,
                );
            })
            .expect("failed to spawn AURELIS audio worker thread");

        Self {
            tx,
            shared,
            audio_meta,
            visualizer_buffer,
            worker: Some(handle),
        }
    }

    /// Starts an audio engine with a custom output backend (used by headless unit tests).
    pub fn with_output_factory(
        output_factory: OutputFactory,
        on_state_change: Option<StateChangeCallback>,
    ) -> Self {
        let (tx, rx) = sync_channel(COMMAND_CHANNEL_CAPACITY);
        let shared = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let audio_meta = Arc::new(Mutex::new((None, None)));
        let visualizer_buffer = Arc::new(Mutex::new(Vec::new()));
        let worker_shared = Arc::clone(&shared);
        let worker_vis = Arc::clone(&visualizer_buffer);

        let handle = std::thread::Builder::new()
            .name("aurelis-audio-worker".into())
            .spawn(move || {
                run_worker_with_mode(
                    rx,
                    worker_shared,
                    WorkerOutputMode::Custom(output_factory),
                    AudioProcessingSettings::default(),
                    Arc::new(Mutex::new((None, None))),
                    worker_vis,
                    on_state_change,
                );
            })
            .expect("failed to spawn AURELIS audio worker thread");

        Self {
            tx,
            shared,
            audio_meta,
            visualizer_buffer,
            worker: Some(handle),
        }
    }

    fn send_and_wait(
        &self,
        make_cmd: impl FnOnce(
            std::sync::mpsc::Sender<Result<PlaybackSnapshot, AppError>>,
        ) -> EngineCommand,
    ) -> Result<PlaybackSnapshot, AppError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        self.tx
            .send(make_cmd(reply_tx))
            .map_err(|_| AppError::Internal("Audio worker is unavailable.".into()))?;
        reply_rx
            .recv()
            .map_err(|_| AppError::Internal("Audio worker dropped reply.".into()))?
    }

    pub fn load(&self, path: PathBuf) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Load { path, reply })
    }

    pub fn play(&self) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Play { reply })
    }

    pub fn pause(&self) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Pause { reply })
    }

    pub fn resume(&self) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Resume { reply })
    }

    pub fn stop(&self) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Stop { reply })
    }

    pub fn restart(&self) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Restart { reply })
    }

    pub fn unload(&self, message: Option<String>) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Unload { message, reply })
    }

    pub fn seek(&self, position_ms: u64) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::Seek { position_ms, reply })
    }

    pub fn set_volume(&self, volume: f32) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::SetVolume { volume, reply })
    }

    pub fn set_mute(&self, muted: bool) -> Result<PlaybackSnapshot, AppError> {
        self.send_and_wait(|reply| EngineCommand::SetMute { muted, reply })
    }

    pub fn get_state(&self) -> Result<PlaybackSnapshot, AppError> {
        self.shared
            .lock()
            .map(|g| g.clone())
            .map_err(|_| AppError::Internal("Playback state lock poisoned.".into()))
    }

    pub fn set_processing(&self, settings: AudioProcessingSettings) -> Result<(), AppError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        self.tx
            .send(EngineCommand::SetProcessing {
                settings,
                reply: reply_tx,
            })
            .map_err(|_| AppError::Internal("Audio worker is unavailable.".into()))?;
        reply_rx
            .recv()
            .map_err(|_| AppError::Internal("Audio worker dropped reply.".into()))?
    }

    pub fn set_output_device(
        &self,
        device_name: Option<String>,
    ) -> Result<(Option<String>, Option<String>), AppError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        self.tx
            .send(EngineCommand::SetOutputDevice {
                device_name,
                reply: reply_tx,
            })
            .map_err(|_| AppError::Internal("Audio worker is unavailable.".into()))?;
        reply_rx
            .recv()
            .map_err(|_| AppError::Internal("Audio worker dropped reply.".into()))?
    }

    pub fn audio_output_meta(&self) -> (Option<String>, Option<String>) {
        self.audio_meta
            .lock()
            .map(|g| g.clone())
            .unwrap_or((None, None))
    }

    pub fn get_visualizer_data(&self) -> (Vec<f32>, bool) {
        let is_playing = self
            .shared
            .lock()
            .map(|s| s.status == crate::domain::PlaybackStatus::Playing)
            .unwrap_or(false);
        let samples = if is_playing {
            self.visualizer_buffer
                .lock()
                .map(|buf| buf.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        (samples, is_playing)
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::audio::output::tests::SimulatedOutput;
    use crate::domain::PlaybackStatus;
    use std::time::Duration;

    fn simulated_engine() -> AudioEngine {
        AudioEngine::with_output_factory(
            Box::new(|volume, muted| {
                let (out, prod) = SimulatedOutput::new(44_100, 2, volume, muted);
                Ok((Box::new(out), prod))
            }),
            None,
        )
    }

    #[test]
    fn simulated_playback_transitions_pause_resume_seek_stop_and_eof() {
        let mut path = std::env::temp_dir();
        path.push(format!("aurelis_engine_test_{}.mp3", std::process::id()));
        write_test_mp3(&path, 25);

        let engine = simulated_engine();

        // Play before load fails cleanly.
        assert!(engine.play().is_err());

        // Load -> Loaded.
        let snap = engine.load(path.clone()).expect("load mp3");
        assert_eq!(snap.status, PlaybackStatus::Loaded);
        assert_eq!(snap.sample_rate, Some(44_100));

        // Play -> Playing, then Pause -> Paused, then Resume -> Playing.
        let snap = engine.play().expect("play");
        assert_eq!(snap.status, PlaybackStatus::Playing);

        let snap = engine.pause().expect("pause");
        assert_eq!(snap.status, PlaybackStatus::Paused);

        let snap = engine.resume().expect("resume");
        assert_eq!(snap.status, PlaybackStatus::Playing);

        // Seek while playing.
        let snap = engine.seek(100).expect("seek");
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert!(snap.position_ms > 0);

        // Seek while paused preserves Paused state and updates position.
        engine.pause().expect("pause before seek");
        let paused_seek = engine.seek(350).expect("seek while paused");
        assert_eq!(paused_seek.status, PlaybackStatus::Paused);
        assert!(paused_seek.position_ms >= 250);

        // Seek near the end of track succeeds cleanly without out-of-range errors.
        let dur = paused_seek.duration_ms.unwrap_or(500);
        let near_end = engine.seek(dur).expect("seek near end");
        assert!(near_end.position_ms <= dur);

        // Stop resets to Stopped at position 0.
        let snap = engine.stop().expect("stop");
        assert_eq!(snap.status, PlaybackStatus::Stopped);
        assert_eq!(snap.position_ms, 0);

        // Seeking while Stopped then playing resumes from sought position.
        let seek_stopped = engine.seek(250).expect("seek while stopped");
        assert_eq!(seek_stopped.status, PlaybackStatus::Paused);
        let resumed_from_seek = engine.play().expect("play after seek");
        assert_eq!(resumed_from_seek.status, PlaybackStatus::Playing);
        assert!(resumed_from_seek.position_ms >= 200);
        engine.stop().expect("stop before EOF test");

        // Play through to EOF -> Completed.
        engine.play().expect("play to completion");
        let mut completed = false;
        for _ in 0..120 {
            if engine.get_state().unwrap().status == PlaybackStatus::Completed {
                completed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(completed, "simulated engine should reach Completed on EOF");

        drop(engine);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn volume_bounds_and_mute_preserve_level() {
        let engine = simulated_engine();
        assert!(engine.set_volume(-0.1).is_err());
        assert!(engine.set_volume(1.1).is_err());
        assert!(engine.set_volume(f32::NAN).is_err());

        let snap = engine.set_volume(0.42).expect("valid volume");
        assert!((snap.volume - 0.42).abs() < 1e-6);

        let snap = engine.set_mute(true).expect("mute");
        assert!(snap.muted);
        assert!((snap.volume - 0.42).abs() < 1e-6);

        let snap = engine.set_mute(false).expect("unmute");
        assert!(!snap.muted);
    }
}
