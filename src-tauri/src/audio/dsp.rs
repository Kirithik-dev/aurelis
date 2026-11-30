use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

use crate::domain::{AudioProcessingSettings, EqPreset, EQ_BAND_FREQUENCIES_HZ};

const PEAKING_Q: f64 = SQRT_2;
const BASS_BOOST_FREQ_HZ: f64 = 100.0;
const BASS_BOOST_SLOPE: f64 = FRAC_1_SQRT_2;

/// Returns the built-in 10-band equalizer presets matching `EQ_BAND_FREQUENCIES_HZ`.
pub fn builtin_eq_presets() -> Vec<EqPreset> {
    vec![
        EqPreset {
            name: "Flat".into(),
            bands_db: vec![0.0; 10],
        },
        EqPreset {
            name: "Rock".into(),
            bands_db: vec![4.5, 3.5, 1.5, -1.0, -2.0, -0.5, 2.0, 3.5, 4.5, 4.0],
        },
        EqPreset {
            name: "Pop".into(),
            bands_db: vec![-1.5, 1.0, 3.0, 4.0, 2.5, 0.0, -1.0, 1.5, 2.5, 3.0],
        },
        EqPreset {
            name: "Classical".into(),
            bands_db: vec![3.5, 2.5, 1.5, 0.0, -1.5, -1.5, 0.0, 2.0, 3.5, 4.0],
        },
        EqPreset {
            name: "Jazz".into(),
            bands_db: vec![3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.5, 3.0, 3.5],
        },
        EqPreset {
            name: "Bass Boost".into(),
            bands_db: vec![6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        },
        EqPreset {
            name: "Vocal".into(),
            bands_db: vec![-2.5, -2.0, -1.0, 1.5, 4.0, 4.5, 3.0, 1.5, -0.5, -1.5],
        },
    ]
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    bypass: bool,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            bypass: true,
        }
    }
}

impl BiquadCoeffs {
    fn peaking(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if sample_rate <= 0.0 || gain_db.abs() < 0.01 {
            return Self::default();
        }
        let safe_freq = freq_hz.clamp(10.0, sample_rate * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = (2.0 * PI * safe_freq) / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q);

        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha / a) / a0,
            bypass: false,
        }
    }

    fn low_shelf(sample_rate: f64, freq_hz: f64, slope: f64, gain_db: f64) -> Self {
        if sample_rate <= 0.0 || gain_db.abs() < 0.01 {
            return Self::default();
        }
        let safe_freq = freq_hz.clamp(10.0, sample_rate * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = (2.0 * PI * safe_freq) / sample_rate;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = (sin_w / 2.0) * ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        if c.bypass {
            return x;
        }
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

/// Real-time multi-channel audio processor running inside the worker decode/resampling loop.
pub struct DspProcessor {
    settings: AudioProcessingSettings,
    sample_rate: u32,
    channels: usize,
    band_coeffs: [BiquadCoeffs; EQ_BAND_FREQUENCIES_HZ.len()],
    bass_coeffs: BiquadCoeffs,
    /// `[channel * bands + band]`
    band_states: Vec<BiquadState>,
    bass_states: Vec<BiquadState>,
    preamp_linear: f64,
}

impl DspProcessor {
    pub fn new(initial: AudioProcessingSettings) -> Self {
        let mut proc = Self {
            settings: initial,
            sample_rate: 0,
            channels: 0,
            band_coeffs: [BiquadCoeffs::default(); EQ_BAND_FREQUENCIES_HZ.len()],
            bass_coeffs: BiquadCoeffs::default(),
            band_states: Vec::new(),
            bass_states: Vec::new(),
            preamp_linear: 1.0,
        };
        proc.recompute_coefficients();
        proc
    }

    pub fn update_settings(&mut self, next: AudioProcessingSettings) {
        self.settings = next;
        self.recompute_coefficients();
    }

    pub fn reset(&mut self) {
        for s in &mut self.band_states {
            *s = BiquadState::default();
        }
        for s in &mut self.bass_states {
            *s = BiquadState::default();
        }
    }

    pub fn is_passthrough(&self) -> bool {
        let eq_active =
            self.settings.eq_enabled && self.settings.eq_bands_db.iter().any(|&g| g.abs() >= 0.01);
        let bass_active = self.settings.bass_boost_db >= 0.01;
        let preamp_active = self.settings.preamp_db.abs() >= 0.01;
        !eq_active && !bass_active && !preamp_active
    }

    pub fn process_interleaved(&mut self, samples: &mut [f32], sample_rate: u32, channels: usize) {
        if samples.is_empty() || sample_rate == 0 || channels == 0 {
            return;
        }
        if self.sample_rate != sample_rate || self.channels != channels {
            self.sample_rate = sample_rate;
            self.channels = channels;
            let n_bands = EQ_BAND_FREQUENCIES_HZ.len();
            self.band_states = vec![BiquadState::default(); channels * n_bands];
            self.bass_states = vec![BiquadState::default(); channels];
            self.recompute_coefficients();
        }

        if self.is_passthrough() {
            return;
        }

        let n_bands = EQ_BAND_FREQUENCIES_HZ.len();
        let use_eq = self.settings.eq_enabled;
        let use_bass = !self.bass_coeffs.bypass;
        let preamp = self.preamp_linear;
        let soft_limit = self.settings.soft_limiter_enabled;

        for frame in samples.chunks_exact_mut(channels) {
            for (ch, sample_ref) in frame.iter_mut().enumerate() {
                let mut x = f64::from(*sample_ref);
                if use_eq {
                    let base = ch * n_bands;
                    for b in 0..n_bands {
                        x = self.band_states[base + b].process(x, &self.band_coeffs[b]);
                    }
                }
                if use_bass {
                    x = self.bass_states[ch].process(x, &self.bass_coeffs);
                }
                x *= preamp;
                if soft_limit {
                    x = soft_knee_limit(x);
                } else {
                    x = x.clamp(-1.0, 1.0);
                }
                *sample_ref = x as f32;
            }
        }
    }

    fn recompute_coefficients(&mut self) {
        self.preamp_linear = 10.0_f64.powf(f64::from(self.settings.preamp_db) / 20.0);
        if self.sample_rate == 0 {
            return;
        }
        let sr = f64::from(self.sample_rate);
        for (i, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
            let gain = if self.settings.eq_enabled {
                f64::from(*self.settings.eq_bands_db.get(i).unwrap_or(&0.0)).clamp(-12.0, 12.0)
            } else {
                0.0
            };
            self.band_coeffs[i] = BiquadCoeffs::peaking(sr, f64::from(freq), PEAKING_Q, gain);
        }
        self.bass_coeffs = BiquadCoeffs::low_shelf(
            sr,
            BASS_BOOST_FREQ_HZ,
            BASS_BOOST_SLOPE,
            f64::from(self.settings.bass_boost_db).clamp(0.0, 12.0),
        );
    }
}

#[inline]
fn soft_knee_limit(x: f64) -> f64 {
    let abs_x = x.abs();
    const THRESHOLD: f64 = 0.90;
    const HEADROOM: f64 = 0.095;
    if abs_x <= THRESHOLD {
        return x;
    }
    let excess = (abs_x - THRESHOLD) / HEADROOM;
    let limited = THRESHOLD + HEADROOM * excess.tanh();
    x.signum() * limited.min(0.999)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_wave(freq_hz: f64, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let v = amp * ((2.0 * PI * freq_hz * (n as f64)) / f64::from(sample_rate)).sin() as f32;
            out.push(v);
            out.push(v);
        }
        out
    }

    fn rms(samples: &[f32]) -> f64 {
        let skip = samples.len() / 3;
        let slice = &samples[skip..];
        let sum: f64 = slice.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        (sum / (slice.len() as f64)).sqrt()
    }

    #[test]
    fn flat_or_disabled_eq_is_bit_exact_passthrough() {
        let input = sine_wave(1_000.0, 48_000, 2_048, 0.5);
        let mut processed = input.clone();
        let mut dsp = DspProcessor::new(AudioProcessingSettings::default());
        dsp.process_interleaved(&mut processed, 48_000, 2);
        assert_eq!(processed, input);
    }

    #[test]
    fn eq_and_bass_boost_measurably_boost_low_frequencies_and_limiter_prevents_clipping() {
        let bass_in = sine_wave(64.0, 48_000, 4_096, 0.45);
        let mid_in = sine_wave(1_000.0, 48_000, 4_096, 0.45);

        let mut settings = AudioProcessingSettings {
            eq_enabled: true,
            bass_boost_db: 4.0,
            preamp_db: 3.0,
            soft_limiter_enabled: true,
            ..Default::default()
        };
        settings.eq_bands_db[1] = 10.0; // +10 dB at 64 Hz

        let mut dsp = DspProcessor::new(settings);
        let mut bass_out = bass_in.clone();
        dsp.process_interleaved(&mut bass_out, 48_000, 2);
        dsp.reset();
        let mut mid_out = mid_in.clone();
        dsp.process_interleaved(&mut mid_out, 48_000, 2);

        let bass_gain_ratio = rms(&bass_out) / rms(&bass_in);
        let mid_gain_ratio = rms(&mid_out) / rms(&mid_in);
        assert!(bass_gain_ratio > mid_gain_ratio * 1.5);
        assert!(bass_out.iter().all(|&s| s.abs() < 1.0 && s.is_finite()));
    }
}
