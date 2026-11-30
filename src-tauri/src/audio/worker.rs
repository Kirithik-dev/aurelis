use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ringbuf::traits::{Observer, Producer};
use ringbuf::HeapProd;

use crate::audio::converter::convert_interleaved_f32;
use crate::audio::decoder::{DecodeOutcome, Mp3Decoder};
use crate::audio::dsp::DspProcessor;
use crate::audio::engine::StateChangeCallback;
use crate::audio::output::{CpalOutput, OutputBackend};
use crate::domain::{AudioProcessingSettings, PlaybackSnapshot, PlaybackStatus};
use crate::errors::AppError;

pub type OutputDeviceStatus = (Option<String>, Option<String>);

/// Commands sent from `AudioEngine` to the dedicated audio worker thread.
pub enum EngineCommand {
    Load {
        path: PathBuf,
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Play {
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Pause {
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Resume {
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Stop {
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Restart {
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Unload {
        message: Option<String>,
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    Seek {
        position_ms: u64,
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    SetVolume {
        volume: f32,
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    SetMute {
        muted: bool,
        reply: Sender<Result<PlaybackSnapshot, AppError>>,
    },
    SetProcessing {
        settings: AudioProcessingSettings,
        reply: Sender<Result<(), AppError>>,
    },
    SetOutputDevice {
        device_name: Option<String>,
        reply: Sender<Result<OutputDeviceStatus, AppError>>,
    },
    Shutdown,
}

pub enum WorkerOutputMode {
    Cpal,
    Custom(OutputFactory),
}

pub type OutputFactory =
    Box<dyn Fn(f32, bool) -> Result<(Box<dyn OutputBackend>, HeapProd<f32>), AppError> + Send>;

pub fn default_cpal_factory() -> OutputFactory {
    Box::new(|volume, muted| {
        let (out, prod) = CpalOutput::open_default(volume, muted)?;
        Ok((Box::new(out), prod))
    })
}

struct WorkerState {
    decoder: Option<Mp3Decoder>,
    output: Option<Box<dyn OutputBackend>>,
    prod: Option<HeapProd<f32>>,
    snapshot: PlaybackSnapshot,
    dsp: DspProcessor,
    preferred_device_name: Option<String>,
    active_device_name: Option<String>,
    fallback_notice: Option<String>,
    audio_meta: Arc<Mutex<(Option<String>, Option<String>)>>,
    visualizer_buffer: Arc<Mutex<Vec<f32>>>,
    seek_base_ms: u64,
    eof_reached: bool,
    pending_samples: Vec<f32>,
    pending_offset: usize,
    decode_scratch: Vec<f32>,
    converted_scratch: Vec<f32>,
    last_snapshot_publish: Instant,
    last_recovery_attempt: Instant,
}

impl WorkerState {
    fn new(
        shared: &Arc<Mutex<PlaybackSnapshot>>,
        initial_processing: AudioProcessingSettings,
        audio_meta: Arc<Mutex<(Option<String>, Option<String>)>>,
        visualizer_buffer: Arc<Mutex<Vec<f32>>>,
    ) -> Self {
        let initial = shared.lock().map(|g| g.clone()).unwrap_or_default();
        let preferred_device_name = initial_processing.output_device_name.clone();
        Self {
            decoder: None,
            output: None,
            prod: None,
            snapshot: initial,
            dsp: DspProcessor::new(initial_processing),
            preferred_device_name,
            active_device_name: None,
            fallback_notice: None,
            audio_meta,
            visualizer_buffer,
            seek_base_ms: 0,
            eof_reached: false,
            pending_samples: Vec::new(),
            pending_offset: 0,
            decode_scratch: Vec::new(),
            converted_scratch: Vec::new(),
            last_snapshot_publish: Instant::now(),
            last_recovery_attempt: Instant::now(),
        }
    }

    fn update_audio_meta(&self) {
        if let Ok(mut guard) = self.audio_meta.lock() {
            *guard = (
                self.active_device_name.clone(),
                self.fallback_notice.clone(),
            );
        }
    }

    fn current_position_ms(&self) -> u64 {
        let played_ms = match &self.output {
            Some(out) if out.sample_rate() > 0 => {
                let frames = out.controls().played_frames.load(Ordering::Relaxed);
                (frames * 1_000) / u64::from(out.sample_rate())
            }
            _ => 0,
        };
        let pos = self.seek_base_ms.saturating_add(played_ms);
        match self.snapshot.duration_ms {
            Some(dur) => pos.min(dur),
            None => pos,
        }
    }

    fn publish_snapshot(
        &mut self,
        shared: &Arc<Mutex<PlaybackSnapshot>>,
        on_change: Option<&(dyn Fn(&PlaybackSnapshot) + Send + Sync)>,
        force_emit: bool,
    ) {
        self.snapshot.position_ms = self.current_position_ms();
        if let Ok(mut guard) = shared.lock() {
            *guard = self.snapshot.clone();
        }
        self.last_snapshot_publish = Instant::now();
        if force_emit {
            if let Some(cb) = on_change {
                cb(&self.snapshot);
            }
        }
    }

    fn clear_buffers(&mut self) {
        self.pending_samples.clear();
        self.pending_offset = 0;
        if let Some(out) = &mut self.output {
            out.controls()
                .flush_requested
                .store(true, Ordering::Release);
            out.controls().played_frames.store(0, Ordering::Relaxed);
            out.drain_if_simulated();
        }
    }
}

pub fn run_worker(
    rx: Receiver<EngineCommand>,
    shared: Arc<Mutex<PlaybackSnapshot>>,
    output_factory: OutputFactory,
    on_state_change: Option<StateChangeCallback>,
) {
    run_worker_with_mode(
        rx,
        shared,
        WorkerOutputMode::Custom(output_factory),
        AudioProcessingSettings::default(),
        Arc::new(Mutex::new((None, None))),
        Arc::new(Mutex::new(Vec::new())),
        on_state_change,
    );
}

pub fn run_worker_with_mode(
    rx: Receiver<EngineCommand>,
    shared: Arc<Mutex<PlaybackSnapshot>>,
    output_mode: WorkerOutputMode,
    initial_processing: AudioProcessingSettings,
    audio_meta: Arc<Mutex<(Option<String>, Option<String>)>>,
    visualizer_buffer: Arc<Mutex<Vec<f32>>>,
    on_state_change: Option<StateChangeCallback>,
) {
    let mut state = WorkerState::new(&shared, initial_processing, audio_meta, visualizer_buffer);
    let emit_ref = on_state_change.as_deref();

    loop {
        let timeout = if state.snapshot.status == PlaybackStatus::Playing {
            Duration::from_millis(8)
        } else if state.snapshot.status == PlaybackStatus::Error && state.decoder.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_millis(50)
        };

        match rx.recv_timeout(timeout) {
            Ok(EngineCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(out) = &mut state.output {
                    let _ = out.set_active(false);
                }
                state.output = None;
                state.prod = None;
                state.decoder = None;
                break;
            }
            Ok(cmd) => {
                handle_command(cmd, &mut state, &shared, &output_mode, emit_ref);
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        // Check for CPAL device disconnection.
        let disconnected = state
            .output
            .as_ref()
            .is_some_and(|out| out.is_disconnected());
        if disconnected && state.snapshot.status != PlaybackStatus::Error {
            state.snapshot.status = PlaybackStatus::Error;
            state.snapshot.error_message = Some(
                "Audio output device disconnected. Falling back cleanly when available.".into(),
            );
            state.publish_snapshot(&shared, emit_ref, true);
        }

        // Attempt safe device recovery (with automatic default fallback if selected device vanished).
        if state.snapshot.status == PlaybackStatus::Error
            && state.output.as_ref().is_some_and(|o| o.is_disconnected())
            && state.last_recovery_attempt.elapsed() >= Duration::from_secs(1)
        {
            state.last_recovery_attempt = Instant::now();
            if let Ok(opened) = open_with_mode(
                &output_mode,
                state.preferred_device_name.as_deref(),
                state.snapshot.volume,
                state.snapshot.muted,
            ) {
                state.output = Some(opened.output);
                state.prod = Some(opened.prod);
                state.active_device_name = opened.active_device;
                state.fallback_notice = opened.fallback_notice;
                state.update_audio_meta();
                state.seek_base_ms = state.snapshot.position_ms;
                state.snapshot.error_message = None;
                state.snapshot.status = PlaybackStatus::Paused;
                state.publish_snapshot(&shared, emit_ref, true);
            }
        }

        if state.snapshot.status == PlaybackStatus::Playing {
            pump_audio(&mut state, &shared, emit_ref);
        }
    }
}

struct OpenedBackend {
    output: Box<dyn OutputBackend>,
    active_device: Option<String>,
    fallback_notice: Option<String>,
    prod: HeapProd<f32>,
}

fn open_with_mode(
    mode: &WorkerOutputMode,
    preferred_device: Option<&str>,
    volume: f32,
    muted: bool,
) -> Result<OpenedBackend, AppError> {
    match mode {
        WorkerOutputMode::Cpal => {
            let opened = CpalOutput::open_device(preferred_device, volume, muted)?;
            Ok(OpenedBackend {
                output: Box::new(opened.output),
                active_device: opened.active_device,
                fallback_notice: opened.fallback_notice,
                prod: opened.prod,
            })
        }
        WorkerOutputMode::Custom(factory) => {
            let (output, prod) = factory(volume, muted)?;
            Ok(OpenedBackend {
                output,
                active_device: preferred_device.map(str::to_string),
                fallback_notice: None,
                prod,
            })
        }
    }
}

fn handle_command(
    cmd: EngineCommand,
    state: &mut WorkerState,
    shared: &Arc<Mutex<PlaybackSnapshot>>,
    output_mode: &WorkerOutputMode,
    emit_ref: Option<&(dyn Fn(&PlaybackSnapshot) + Send + Sync)>,
) {
    match cmd {
        EngineCommand::Load { path, reply } => {
            if let Some(out) = &mut state.output {
                let _ = out.set_active(false);
            }
            state.clear_buffers();
            state.dsp.reset();

            let res = (|| -> Result<PlaybackSnapshot, AppError> {
                let decoder = Mp3Decoder::open(&path)?;
                let opened = open_with_mode(
                    output_mode,
                    state.preferred_device_name.as_deref(),
                    state.snapshot.volume,
                    state.snapshot.muted,
                )?;
                state.active_device_name = opened.active_device;
                state.fallback_notice = opened.fallback_notice;
                state.update_audio_meta();

                let file_name = path.file_name().and_then(|n| n.to_str()).map(String::from);

                state.snapshot.status = PlaybackStatus::Loaded;
                state.snapshot.file_name = file_name;
                state.snapshot.file_path = Some(path.display().to_string());
                state.snapshot.duration_ms = decoder.duration_ms();
                state.snapshot.sample_rate = Some(decoder.sample_rate());
                state.snapshot.channels = Some(decoder.channels() as u16);
                state.snapshot.error_message = None;
                state.seek_base_ms = 0;
                state.eof_reached = false;
                state.decoder = Some(decoder);
                state.output = Some(opened.output);
                state.prod = Some(opened.prod);
                state.publish_snapshot(shared, emit_ref, true);
                Ok(state.snapshot.clone())
            })();

            if let Err(ref err) = res {
                state.snapshot.status = PlaybackStatus::Error;
                state.snapshot.error_message = Some(err.to_string());
                state.publish_snapshot(shared, emit_ref, true);
            }
            let _ = reply.send(res);
        }
        EngineCommand::Play { reply } => {
            let res = start_or_resume_playback(state, shared, output_mode, emit_ref, true);
            let _ = reply.send(res);
        }
        EngineCommand::Resume { reply } => {
            let res = start_or_resume_playback(state, shared, output_mode, emit_ref, false);
            let _ = reply.send(res);
        }
        EngineCommand::Pause { reply } => {
            let res = match state.snapshot.status {
                PlaybackStatus::Playing => {
                    if let Some(out) = &mut state.output {
                        let _ = out.set_active(false);
                    }
                    state.seek_base_ms = state.current_position_ms();
                    if let Some(out) = &state.output {
                        out.controls().played_frames.store(0, Ordering::Relaxed);
                    }
                    state.snapshot.status = PlaybackStatus::Paused;
                    state.publish_snapshot(shared, emit_ref, true);
                    Ok(state.snapshot.clone())
                }
                PlaybackStatus::Paused => Ok(state.snapshot.clone()),
                _ => Err(AppError::InvalidInput(
                    "Cannot pause when no track is playing.".into(),
                )),
            };
            let _ = reply.send(res);
        }
        EngineCommand::Stop { reply } => {
            if state.decoder.is_none() {
                let _ = reply.send(Err(AppError::InvalidInput("No track is loaded.".into())));
                return;
            }
            if let Some(out) = &mut state.output {
                let _ = out.set_active(false);
            }
            state.clear_buffers();
            state.dsp.reset();
            if let Some(decoder) = &mut state.decoder {
                let _ = decoder.seek(0);
            }
            state.seek_base_ms = 0;
            state.eof_reached = false;
            state.snapshot.status = PlaybackStatus::Stopped;
            state.snapshot.error_message = None;
            state.publish_snapshot(shared, emit_ref, true);
            let _ = reply.send(Ok(state.snapshot.clone()));
        }
        EngineCommand::Restart { reply } => {
            let res = restart_current_track(state, shared, output_mode, emit_ref);
            let _ = reply.send(res);
        }
        EngineCommand::Unload { message, reply } => {
            if let Some(out) = &mut state.output {
                let _ = out.set_active(false);
            }
            state.clear_buffers();
            state.decoder = None;
            state.seek_base_ms = 0;
            state.eof_reached = false;
            state.snapshot.status = PlaybackStatus::Stopped;
            state.snapshot.file_name = None;
            state.snapshot.file_path = None;
            state.snapshot.duration_ms = None;
            state.snapshot.sample_rate = None;
            state.snapshot.channels = None;
            state.snapshot.error_message = message;
            state.publish_snapshot(shared, emit_ref, true);
            let _ = reply.send(Ok(state.snapshot.clone()));
        }
        EngineCommand::Seek { position_ms, reply } => {
            let res = (|| -> Result<PlaybackSnapshot, AppError> {
                if state.decoder.is_none() {
                    return Err(AppError::InvalidInput(
                        "Cannot seek when no track is loaded.".into(),
                    ));
                }

                let was_playing = state.snapshot.status == PlaybackStatus::Playing;
                if let Some(out) = &mut state.output {
                    let _ = out.set_active(false);
                }
                state.clear_buffers();
                state.dsp.reset();

                let actual_ms = state
                    .decoder
                    .as_mut()
                    .ok_or_else(|| {
                        AppError::InvalidInput("Cannot seek when no track is loaded.".into())
                    })?
                    .seek(position_ms)?;
                state.seek_base_ms = actual_ms;
                state.eof_reached = false;

                if was_playing {
                    if let Some(out) = &mut state.output {
                        out.set_active(true)?;
                    }
                    state.snapshot.status = PlaybackStatus::Playing;
                    state.snapshot.error_message = None;
                    pump_audio(state, shared, emit_ref);
                } else if matches!(
                    state.snapshot.status,
                    PlaybackStatus::Completed | PlaybackStatus::Stopped | PlaybackStatus::Loaded
                ) {
                    state.snapshot.status = PlaybackStatus::Paused;
                }

                state.publish_snapshot(shared, emit_ref, true);
                Ok(state.snapshot.clone())
            })();
            let _ = reply.send(res);
        }
        EngineCommand::SetVolume { volume, reply } => {
            if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
                let _ = reply.send(Err(AppError::InvalidInput(
                    "Volume must be between 0.0 and 1.0.".into(),
                )));
                return;
            }
            state.snapshot.volume = volume;
            if let Some(out) = &state.output {
                out.controls().set_volume(volume);
            }
            state.publish_snapshot(shared, emit_ref, true);
            let _ = reply.send(Ok(state.snapshot.clone()));
        }
        EngineCommand::SetMute { muted, reply } => {
            state.snapshot.muted = muted;
            if let Some(out) = &state.output {
                out.controls().set_muted(muted);
            }
            state.publish_snapshot(shared, emit_ref, true);
            let _ = reply.send(Ok(state.snapshot.clone()));
        }
        EngineCommand::SetProcessing { settings, reply } => {
            state.dsp.update_settings(settings);
            let _ = reply.send(Ok(()));
        }
        EngineCommand::SetOutputDevice { device_name, reply } => {
            let normalized = device_name
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            state.preferred_device_name = normalized.clone();

            let res = if state.output.is_some() {
                let was_playing = state.snapshot.status == PlaybackStatus::Playing;
                let preserved_pos = state.current_position_ms();
                if let Some(out) = &mut state.output {
                    let _ = out.set_active(false);
                }
                state.output = None;
                state.prod = None;
                state.clear_buffers();
                state.seek_base_ms = preserved_pos;

                match open_with_mode(
                    output_mode,
                    state.preferred_device_name.as_deref(),
                    state.snapshot.volume,
                    state.snapshot.muted,
                ) {
                    Ok(mut opened) => {
                        state.active_device_name = opened.active_device.clone();
                        state.fallback_notice = opened.fallback_notice.clone();
                        state.update_audio_meta();
                        if was_playing {
                            let _ = opened.output.set_active(true);
                        }
                        state.output = Some(opened.output);
                        state.prod = Some(opened.prod);
                        state.snapshot.error_message = None;
                        if was_playing {
                            pump_audio(state, shared, emit_ref);
                        }
                        state.publish_snapshot(shared, emit_ref, true);
                        Ok((opened.active_device, opened.fallback_notice))
                    }
                    Err(err) => Err(err),
                }
            } else {
                Ok((
                    state.active_device_name.clone(),
                    state.fallback_notice.clone(),
                ))
            };
            let _ = reply.send(res);
        }
        EngineCommand::Shutdown => {}
    }
}

fn ensure_output_ready(
    state: &mut WorkerState,
    output_mode: &WorkerOutputMode,
) -> Result<(), AppError> {
    let needs_reopen = state
        .output
        .as_ref()
        .map_or(true, |out| out.is_disconnected());
    if needs_reopen {
        let opened = open_with_mode(
            output_mode,
            state.preferred_device_name.as_deref(),
            state.snapshot.volume,
            state.snapshot.muted,
        )?;
        state.output = Some(opened.output);
        state.prod = Some(opened.prod);
        state.active_device_name = opened.active_device;
        state.fallback_notice = opened.fallback_notice;
        state.update_audio_meta();
        state.snapshot.error_message = None;
    }
    Ok(())
}

fn restart_current_track(
    state: &mut WorkerState,
    shared: &Arc<Mutex<PlaybackSnapshot>>,
    output_mode: &WorkerOutputMode,
    emit_ref: Option<&(dyn Fn(&PlaybackSnapshot) + Send + Sync)>,
) -> Result<PlaybackSnapshot, AppError> {
    if state.decoder.is_none() && state.snapshot.file_path.is_none() {
        return Err(AppError::InvalidInput("No track is loaded.".into()));
    }

    if let Some(out) = &mut state.output {
        let _ = out.set_active(false);
    }
    state.clear_buffers();
    state.dsp.reset();
    ensure_output_ready(state, output_mode)?;

    let seek_res = match &mut state.decoder {
        Some(decoder) => decoder.seek(0),
        None => Err(AppError::InvalidInput("No track is loaded.".into())),
    };

    let actual_ms = match seek_res {
        Ok(ms) => ms,
        Err(_) => {
            let path =
                state.snapshot.file_path.as_deref().ok_or_else(|| {
                    AppError::InvalidInput("No track file path available.".into())
                })?;
            let fresh_decoder = Mp3Decoder::open(std::path::Path::new(path))?;
            state.decoder = Some(fresh_decoder);
            0
        }
    };

    state.seek_base_ms = actual_ms;
    state.eof_reached = false;
    if let Some(out) = &mut state.output {
        out.set_active(true)?;
    }
    state.snapshot.status = PlaybackStatus::Playing;
    state.snapshot.error_message = None;
    pump_audio(state, shared, emit_ref);
    state.publish_snapshot(shared, emit_ref, true);
    Ok(state.snapshot.clone())
}

fn start_or_resume_playback(
    state: &mut WorkerState,
    shared: &Arc<Mutex<PlaybackSnapshot>>,
    output_mode: &WorkerOutputMode,
    emit_ref: Option<&(dyn Fn(&PlaybackSnapshot) + Send + Sync)>,
    allow_restart_on_complete: bool,
) -> Result<PlaybackSnapshot, AppError> {
    if state.decoder.is_none() {
        return Err(AppError::InvalidInput("No MP3 file is loaded.".into()));
    }

    ensure_output_ready(state, output_mode)?;

    if (state.snapshot.status == PlaybackStatus::Completed
        || state.snapshot.status == PlaybackStatus::Stopped)
        && allow_restart_on_complete
    {
        if let Some(decoder) = &mut state.decoder {
            let _ = decoder.seek(0);
        }
        state.clear_buffers();
        state.seek_base_ms = 0;
        state.eof_reached = false;
    }

    if let Some(out) = &mut state.output {
        out.set_active(true)?;
    }
    state.snapshot.status = PlaybackStatus::Playing;
    state.snapshot.error_message = None;
    state.publish_snapshot(shared, emit_ref, true);
    Ok(state.snapshot.clone())
}

fn pump_audio(
    state: &mut WorkerState,
    shared: &Arc<Mutex<PlaybackSnapshot>>,
    emit_ref: Option<&(dyn Fn(&PlaybackSnapshot) + Send + Sync)>,
) {
    let (Some(decoder), Some(output), Some(prod)) =
        (&mut state.decoder, &mut state.output, &mut state.prod)
    else {
        return;
    };

    let out_rate = output.sample_rate();
    let out_channels = output.channels();

    // Fill ring buffer while space is available and EOF hasn't been reached.
    while prod.vacant_len() > 0 {
        if state.pending_offset < state.pending_samples.len() {
            let pushed = prod.push_slice(&state.pending_samples[state.pending_offset..]);
            state.pending_offset += pushed;
            if state.pending_offset < state.pending_samples.len() {
                break;
            }
            state.pending_samples.clear();
            state.pending_offset = 0;
        }

        if state.eof_reached {
            break;
        }

        match decoder.decode_next(&mut state.decode_scratch) {
            Ok(DecodeOutcome::Frames) => {
                convert_interleaved_f32(
                    &state.decode_scratch,
                    decoder.channels(),
                    decoder.sample_rate(),
                    out_channels,
                    out_rate,
                    &mut state.converted_scratch,
                );
                state
                    .dsp
                    .process_interleaved(&mut state.converted_scratch, out_rate, out_channels);

                if let Ok(mut vis) = state.visualizer_buffer.lock() {
                    let take_len = state.converted_scratch.len().min(512);
                    vis.clear();
                    vis.extend_from_slice(&state.converted_scratch[..take_len]);
                }

                std::mem::swap(&mut state.pending_samples, &mut state.converted_scratch);
                state.pending_offset = 0;
            }
            Ok(DecodeOutcome::Eof) => {
                state.eof_reached = true;
                break;
            }
            Err(err) => {
                let _ = output.set_active(false);
                state.snapshot.status = PlaybackStatus::Error;
                state.snapshot.error_message = Some(err.to_string());
                state.publish_snapshot(shared, emit_ref, true);
                return;
            }
        }
    }

    output.drain_if_simulated();

    if state.eof_reached && state.pending_offset >= state.pending_samples.len() && prod.is_empty() {
        let _ = output.set_active(false);
        state.snapshot.status = PlaybackStatus::Completed;
        if let Some(dur) = state.snapshot.duration_ms {
            state.seek_base_ms = dur;
            output.controls().played_frames.store(0, Ordering::Relaxed);
        }
        state.publish_snapshot(shared, emit_ref, true);
        return;
    }

    if state.last_snapshot_publish.elapsed() >= Duration::from_millis(100) {
        state.publish_snapshot(shared, emit_ref, false);
    }
}
