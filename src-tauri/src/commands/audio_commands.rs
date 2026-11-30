use tauri::{Emitter, State};

use crate::app::AppState;
use crate::audio::dsp::builtin_eq_presets;
use crate::audio::output::enumerate_output_devices;
use crate::domain::{
    AudioEngineState, AudioProcessingSettings, AudioVisualizerData, EQ_BAND_FREQUENCIES_HZ,
};
use crate::errors::AppError;

fn build_audio_engine_state(
    state: &AppState,
    settings: AudioProcessingSettings,
    override_notice: Option<String>,
) -> AudioEngineState {
    let output_devices = enumerate_output_devices(settings.output_device_name.as_deref());
    let (active_device, worker_notice) = state.playback_service.audio_output_meta();
    let active_output_device = active_device.or_else(|| {
        output_devices
            .iter()
            .find(|d| d.is_selected)
            .or_else(|| output_devices.iter().find(|d| d.is_default))
            .map(|d| d.name.clone())
    });

    let selected_missing_notice = settings.output_device_name.as_deref().and_then(|sel| {
        if output_devices.iter().any(|d| d.name == sel) {
            None
        } else {
            Some(format!(
                "Saved output device \"{sel}\" is currently unavailable; using system default."
            ))
        }
    });

    AudioEngineState {
        settings,
        band_frequencies_hz: EQ_BAND_FREQUENCIES_HZ.to_vec(),
        presets: builtin_eq_presets(),
        output_devices,
        active_output_device,
        output_fallback_notice: override_notice
            .or(worker_notice)
            .or(selected_missing_notice),
        loudness_normalization_available: false,
        loudness_normalization_note:
            "Unavailable: requires per-track ReplayGain/LUFS loudness analysis.".into(),
    }
}

#[tauri::command]
pub fn audio_get_engine_state(state: State<'_, AppState>) -> Result<AudioEngineState, AppError> {
    let settings = state.settings_service.get_settings()?.audio_processing;
    Ok(build_audio_engine_state(&state, settings, None))
}

#[tauri::command]
pub fn audio_update_processing(
    processing: AudioProcessingSettings,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<AudioEngineState, AppError> {
    let mut current = state.settings_service.get_settings()?;
    current.audio_processing = processing;
    let saved = state.settings_service.update_settings(current)?;
    state
        .playback_service
        .set_processing(saved.audio_processing.clone())?;
    let engine_state = build_audio_engine_state(&state, saved.audio_processing, None);
    let _ = app.emit("audio://processing-changed", &engine_state);
    Ok(engine_state)
}

#[tauri::command]
pub fn audio_reset_eq(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<AudioEngineState, AppError> {
    let mut current = state.settings_service.get_settings()?;
    current.audio_processing.eq_preset = "Flat".into();
    current.audio_processing.eq_bands_db = vec![0.0; EQ_BAND_FREQUENCIES_HZ.len()];
    let saved = state.settings_service.update_settings(current)?;
    state
        .playback_service
        .set_processing(saved.audio_processing.clone())?;
    let engine_state = build_audio_engine_state(&state, saved.audio_processing, None);
    let _ = app.emit("audio://processing-changed", &engine_state);
    Ok(engine_state)
}

#[tauri::command]
pub fn audio_list_output_devices(state: State<'_, AppState>) -> Result<AudioEngineState, AppError> {
    let settings = state.settings_service.get_settings()?.audio_processing;
    Ok(build_audio_engine_state(&state, settings, None))
}

#[tauri::command]
pub fn audio_set_output_device(
    device_name: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<AudioEngineState, AppError> {
    let normalized = device_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut current = state.settings_service.get_settings()?;
    current.audio_processing.output_device_name = normalized.clone();
    let saved = state.settings_service.update_settings(current)?;
    let (_active, notice) = state.playback_service.set_output_device(normalized)?;
    let engine_state = build_audio_engine_state(&state, saved.audio_processing, notice);
    let _ = app.emit("audio://processing-changed", &engine_state);
    Ok(engine_state)
}

#[tauri::command]
pub fn audio_reset_enhancements(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<AudioEngineState, AppError> {
    let mut current = state.settings_service.get_settings()?;
    current.audio_processing.eq_enabled = false;
    current.audio_processing.eq_preset = "Flat".into();
    current.audio_processing.eq_bands_db = vec![0.0; EQ_BAND_FREQUENCIES_HZ.len()];
    current.audio_processing.preamp_db = 0.0;
    current.audio_processing.bass_boost_db = 0.0;
    current.audio_processing.soft_limiter_enabled = true;
    let saved = state.settings_service.update_settings(current)?;
    state
        .playback_service
        .set_processing(saved.audio_processing.clone())?;
    let engine_state = build_audio_engine_state(&state, saved.audio_processing, None);
    let _ = app.emit("audio://processing-changed", &engine_state);
    Ok(engine_state)
}

#[tauri::command]
pub fn audio_get_visualizer_data(
    state: State<'_, AppState>,
) -> Result<AudioVisualizerData, AppError> {
    let (raw_samples, is_playing) = state.playback_service.get_visualizer_data();
    let num_bins = 32;
    if !is_playing || raw_samples.is_empty() {
        return Ok(AudioVisualizerData {
            waveform: vec![0.0; 64],
            spectrum: vec![0.0; num_bins],
            is_playing: false,
        });
    }

    // Downsample raw_samples into 64 waveform points
    let wave_len = 64;
    let chunk_size = (raw_samples.len() / wave_len).max(1);
    let mut waveform = Vec::with_capacity(wave_len);
    for i in 0..wave_len {
        let start = i * chunk_size;
        if start < raw_samples.len() {
            let end = (start + chunk_size).min(raw_samples.len());
            let avg: f32 = raw_samples[start..end].iter().sum::<f32>() / (end - start) as f32;
            waveform.push(avg.clamp(-1.0, 1.0));
        } else {
            waveform.push(0.0);
        }
    }

    // Compute pseudo-spectrum frequency bands from RMS across sub-blocks
    let bin_size = (raw_samples.len() / num_bins).max(1);
    let mut spectrum = Vec::with_capacity(num_bins);
    for i in 0..num_bins {
        let start = i * bin_size;
        if start < raw_samples.len() {
            let end = (start + bin_size).min(raw_samples.len());
            let sum_sq: f32 = raw_samples[start..end].iter().map(|&s| s * s).sum();
            let rms = (sum_sq / (end - start) as f32).sqrt();
            // Scale and apply a soft curve for visual liveliness
            let mag = (rms * 2.8).min(1.0);
            spectrum.push(mag);
        } else {
            spectrum.push(0.0);
        }
    }

    Ok(AudioVisualizerData {
        waveform,
        spectrum,
        is_playing: true,
    })
}
