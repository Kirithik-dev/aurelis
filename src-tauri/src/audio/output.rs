use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, Stream, SupportedStreamConfig};
use ringbuf::traits::{Consumer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::domain::AudioOutputDeviceInfo;
use crate::errors::AppError;

/// Shared lock-free control block read by the real-time audio callback.
pub struct CallbackControls {
    pub playing: AtomicBool,
    pub muted: AtomicBool,
    pub volume_bits: AtomicU32,
    pub flush_requested: AtomicBool,
    pub device_disconnected: AtomicBool,
    pub played_frames: AtomicU64,
    pub sample_rate: u32,
    pub channels: usize,
}

impl CallbackControls {
    pub fn new(sample_rate: u32, channels: usize, volume: f32, muted: bool) -> Self {
        Self {
            playing: AtomicBool::new(false),
            muted: AtomicBool::new(muted),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            flush_requested: AtomicBool::new(false),
            device_disconnected: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
            sample_rate,
            channels,
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
    }

    pub fn target_gain(&self) -> f32 {
        if self.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
        }
    }
}

/// Abstract audio output backend so unit tests can simulate playback without hardware.
/// Created and owned exclusively on the dedicated audio worker thread.
pub trait OutputBackend {
    fn sample_rate(&self) -> u32;
    fn channels(&self) -> usize;
    fn controls(&self) -> &Arc<CallbackControls>;
    fn set_active(&mut self, active: bool) -> Result<(), AppError>;
    fn is_disconnected(&self) -> bool;
    /// Drains any buffered samples when using a simulated backend; real CPAL streams
    /// drain inside the callback via `flush_requested`.
    fn drain_if_simulated(&mut self) {}
}

/// Real Windows audio output stream backed by CPAL (WASAPI).
pub struct CpalOutput {
    _stream: Stream,
    controls: Arc<CallbackControls>,
    sample_rate: u32,
    channels: usize,
}

/// Bundle returned when opening a CPAL output device.
pub struct OpenedCpalDevice {
    pub output: CpalOutput,
    pub active_device: Option<String>,
    pub fallback_notice: Option<String>,
    pub prod: HeapProd<f32>,
}

impl CpalOutput {
    /// Opens the default Windows audio output device and creates a bounded SPSC ring buffer.
    pub fn open_default(volume: f32, muted: bool) -> Result<(Self, HeapProd<f32>), AppError> {
        let opened = Self::open_device(None, volume, muted)?;
        Ok((opened.output, opened.prod))
    }

    /// Opens `preferred_name` if available, or gracefully falls back to the system default device.
    pub fn open_device(
        preferred_name: Option<&str>,
        volume: f32,
        muted: bool,
    ) -> Result<OpenedCpalDevice, AppError> {
        let host = cpal::default_host();
        let preferred = preferred_name.map(str::trim).filter(|s| !s.is_empty());

        let mut fallback_notice: Option<String> = None;
        let device = if let Some(target_name) = preferred {
            let matched = host
                .output_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_name)));
            match matched {
                Some(dev) => dev,
                None => {
                    fallback_notice = Some(format!(
                        "Output device \"{target_name}\" is unavailable; using system default."
                    ));
                    host.default_output_device().ok_or_else(|| {
                        AppError::AudioDeviceUnavailable(
                            "No Windows audio output device found.".into(),
                        )
                    })?
                }
            }
        } else {
            host.default_output_device().ok_or_else(|| {
                AppError::AudioDeviceUnavailable(
                    "No default Windows audio output device found.".into(),
                )
            })?
        };

        let active_name = device.name().ok();
        let supported_config = device.default_output_config().map_err(|err| {
            AppError::AudioDeviceUnavailable(format!(
                "Unable to query audio output configuration: {err}"
            ))
        })?;

        let sample_rate = supported_config.sample_rate().0;
        let channels = usize::from(supported_config.channels()).max(1);
        let sample_format = supported_config.sample_format();

        // ~250 ms bounded buffer of interleaved f32 samples (responsive DSP + low underrun risk).
        let buffer_frames = (sample_rate as usize * 250) / 1_000;
        let rb = HeapRb::<f32>::new(buffer_frames * channels);
        let (prod, cons) = rb.split();

        let controls = Arc::new(CallbackControls::new(sample_rate, channels, volume, muted));
        let stream =
            build_typed_stream(&device, &supported_config, sample_format, cons, &controls)?;

        stream.play().map_err(|err| {
            AppError::AudioOutput(format!("Failed to start audio output stream: {err}"))
        })?;

        Ok(OpenedCpalDevice {
            output: Self {
                _stream: stream,
                controls,
                sample_rate,
                channels,
            },
            active_device: active_name,
            fallback_notice,
            prod,
        })
    }
}

/// Enumerates available Windows CPAL audio output devices cleanly.
pub fn enumerate_output_devices(selected_name: Option<&str>) -> Vec<AudioOutputDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());
    let selected = selected_name.map(str::trim).filter(|s| !s.is_empty());

    let mut seen = HashSet::new();
    let mut devices = Vec::new();
    if let Ok(list) = host.output_devices() {
        for dev in list {
            if let Ok(name) = dev.name() {
                if !name.trim().is_empty() && seen.insert(name.clone()) {
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    let is_selected = match selected {
                        Some(sel) => sel == name,
                        None => is_default,
                    };
                    devices.push(AudioOutputDeviceInfo {
                        name,
                        is_default,
                        is_selected,
                    });
                }
            }
        }
    }
    if let Some(def) = default_name {
        if seen.insert(def.clone()) {
            let is_selected = selected.is_none() || selected == Some(def.as_str());
            devices.push(AudioOutputDeviceInfo {
                name: def,
                is_default: true,
                is_selected,
            });
        }
    }
    devices.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    devices
}

impl OutputBackend for CpalOutput {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn controls(&self) -> &Arc<CallbackControls> {
        &self.controls
    }

    fn set_active(&mut self, active: bool) -> Result<(), AppError> {
        self.controls.set_playing(active);
        Ok(())
    }

    fn is_disconnected(&self) -> bool {
        self.controls.device_disconnected.load(Ordering::Acquire)
    }
}

fn build_typed_stream(
    device: &cpal::Device,
    supported_config: &SupportedStreamConfig,
    sample_format: SampleFormat,
    cons: HeapCons<f32>,
    controls: &Arc<CallbackControls>,
) -> Result<Stream, AppError> {
    let config: cpal::StreamConfig = supported_config.clone().into();
    let err_controls = Arc::clone(controls);
    let err_fn = move |_err| {
        // Real-time error callback: set atomic flag only; never log or allocate.
        err_controls
            .device_disconnected
            .store(true, Ordering::Release);
        err_controls.playing.store(false, Ordering::Release);
    };

    match sample_format {
        SampleFormat::F32 => {
            build_stream_for_sample::<f32>(device, &config, cons, controls, err_fn)
        }
        SampleFormat::I16 => {
            build_stream_for_sample::<i16>(device, &config, cons, controls, err_fn)
        }
        SampleFormat::U16 => {
            build_stream_for_sample::<u16>(device, &config, cons, controls, err_fn)
        }
        other => Err(AppError::AudioOutput(format!(
            "Unsupported Windows output sample format: {other:?}"
        ))),
    }
}

fn build_stream_for_sample<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut cons: HeapCons<f32>,
    controls: &Arc<CallbackControls>,
    err_fn: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<Stream, AppError>
where
    T: Sample + FromSample<f32> + cpal::SizedSample,
{
    let controls = Arc::clone(controls);
    let channels = controls.channels.max(1);
    // ~5 ms gain slew per sample to eliminate volume/mute clicks.
    let ramp_step = 1.0_f32 / ((controls.sample_rate as f32 * 0.005).max(1.0));
    let mut current_gain = controls.target_gain();

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                // Real-time safe: no allocations, no mutexes, no file I/O, no logging.
                if controls.flush_requested.swap(false, Ordering::AcqRel) {
                    while cons.try_pop().is_some() {}
                }

                let target_gain = controls.target_gain();
                let is_playing = controls.playing.load(Ordering::Relaxed);

                if !is_playing {
                    for sample in data.iter_mut() {
                        *sample = T::from_sample(0.0_f32);
                    }
                    current_gain = target_gain;
                    return;
                }

                let mut frames_played = 0_u64;
                for frame in data.chunks_mut(channels) {
                    if current_gain < target_gain {
                        current_gain = (current_gain + ramp_step).min(target_gain);
                    } else if current_gain > target_gain {
                        current_gain = (current_gain - ramp_step).max(target_gain);
                    }

                    let mut had_audio = false;
                    for out_sample in frame.iter_mut() {
                        let s = match cons.try_pop() {
                            Some(v) => {
                                had_audio = true;
                                v * current_gain
                            }
                            None => 0.0_f32,
                        };
                        *out_sample = T::from_sample(s.clamp(-1.0, 1.0));
                    }
                    if had_audio {
                        frames_played += 1;
                    }
                }

                if frames_played > 0 {
                    controls
                        .played_frames
                        .fetch_add(frames_played, Ordering::Relaxed);
                }
            },
            err_fn,
            None,
        )
        .map_err(|err| AppError::AudioOutput(format!("Failed to build output stream: {err}")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ringbuf::traits::Observer;

    /// Headless output backend for deterministic unit testing without audio hardware.
    pub(crate) struct SimulatedOutput {
        controls: Arc<CallbackControls>,
        cons: HeapCons<f32>,
        disconnected: bool,
    }

    impl SimulatedOutput {
        pub(crate) fn new(
            sample_rate: u32,
            channels: usize,
            volume: f32,
            muted: bool,
        ) -> (Self, HeapProd<f32>) {
            let rb = HeapRb::<f32>::new(sample_rate as usize * channels);
            let (prod, cons) = rb.split();
            let controls = Arc::new(CallbackControls::new(sample_rate, channels, volume, muted));
            (
                Self {
                    controls,
                    cons,
                    disconnected: false,
                },
                prod,
            )
        }

        pub(crate) fn consume_chunk(&mut self, max_samples: usize) {
            let mut samples = 0_u64;
            while samples < max_samples as u64 && self.cons.try_pop().is_some() {
                samples += 1;
            }
            let frames = samples / (self.controls.channels.max(1) as u64);
            if frames > 0 {
                self.controls
                    .played_frames
                    .fetch_add(frames, Ordering::Relaxed);
            }
        }
    }

    impl OutputBackend for SimulatedOutput {
        fn sample_rate(&self) -> u32 {
            self.controls.sample_rate
        }

        fn channels(&self) -> usize {
            self.controls.channels
        }

        fn controls(&self) -> &Arc<CallbackControls> {
            &self.controls
        }

        fn set_active(&mut self, active: bool) -> Result<(), AppError> {
            self.controls.set_playing(active);
            Ok(())
        }

        fn is_disconnected(&self) -> bool {
            self.disconnected
        }

        fn drain_if_simulated(&mut self) {
            if self.controls.flush_requested.swap(false, Ordering::AcqRel) {
                while self.cons.try_pop().is_some() {}
            } else if self.controls.playing.load(Ordering::Relaxed) && !self.cons.is_empty() {
                self.consume_chunk(4_096);
            }
        }
    }
}
