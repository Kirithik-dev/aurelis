use std::fs::File;
use std::path::Path;

use symphonia::core::audio::{SampleBuffer, SignalSpec};
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::errors::AppError;

/// Audio file extensions supported by the Symphonia-backed decoder.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "m4a", "aac", "ogg"];

/// Returns `true` if `path` has a supported audio file extension.
pub fn is_supported_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| ext.eq_ignore_ascii_case(supported))
        })
}

/// Returns a human-readable format label for a supported audio path.
pub fn format_label_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp3") => "MP3",
        Some("flac") => "FLAC",
        Some("wav") => "WAV",
        Some("m4a") | Some("aac") => "AAC / M4A",
        Some("ogg") => "OGG Vorbis",
        _ => "Audio",
    }
}

/// Outcome of a single decode step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeOutcome {
    Frames,
    Eof,
}

/// Opens an audio file in read-only mode while allowing external rename/move/delete on Windows.
fn open_audio_file_shared(path: &Path) -> std::io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ (1) | FILE_SHARE_WRITE (2) | FILE_SHARE_DELETE (4)
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x01 | 0x02 | 0x04)
            .open(path)
    }
    #[cfg(not(windows))]
    {
        File::open(path)
    }
}

/// Read-only multi-format audio decoder backed by Symphonia.
pub struct AudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: usize,
    duration_ms: Option<u64>,
    sample_buf: Option<SampleBuffer<f32>>,
    sample_spec: Option<SignalSpec>,
}

pub type Mp3Decoder = AudioDecoder;

impl AudioDecoder {
    /// Opens a supported local audio file in read-only mode and prepares decoding.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if !path.exists() {
            return Err(AppError::FileNotFound(path.display().to_string()));
        }
        if !path.is_file() {
            return Err(AppError::InvalidInput(format!(
                "Selected path is not a file: {}",
                path.display()
            )));
        }

        if !is_supported_audio_path(path) {
            return Err(AppError::UnsupportedOrCorruptAudio(
                "Unsupported audio format. Supported: MP3, FLAC, WAV, M4A, AAC, OGG.".to_string(),
            ));
        }

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("mp3");

        let file = open_audio_file_shared(path).map_err(|err| {
            AppError::FileNotFound(format!("Unable to open {}: {err}", path.display()))
        })?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        hint.with_extension(ext);

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: false,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|err| {
                AppError::UnsupportedOrCorruptAudio(format!("Failed to probe audio stream: {err}"))
            })?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| {
                AppError::UnsupportedOrCorruptAudio(
                    "No supported audio track found in file.".to_string(),
                )
            })?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        let sample_rate = codec_params.sample_rate.ok_or_else(|| {
            AppError::UnsupportedOrCorruptAudio("Missing MP3 sample rate.".to_string())
        })?;
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2).max(1);

        let duration_ms = match (codec_params.n_frames, codec_params.time_base) {
            (Some(frames), Some(tb)) => {
                let time = tb.calc_time(frames);
                Some(time.seconds * 1_000 + ((time.frac * 1_000.0).round() as u64))
            }
            (Some(frames), None) => Some((frames * 1_000) / u64::from(sample_rate)),
            _ => None,
        };

        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|err| {
                AppError::UnsupportedOrCorruptAudio(format!(
                    "Failed to initialize MP3 decoder: {err}"
                ))
            })?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration_ms,
            sample_buf: None,
            sample_spec: None,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.duration_ms
    }

    /// Decodes the next MP3 packet into interleaved `f32` samples.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<DecodeOutcome, AppError> {
        out.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(DecodeOutcome::Eof);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(AppError::UnsupportedOrCorruptAudio(format!(
                        "Error reading MP3 packet: {err}"
                    )));
                }
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let capacity = decoded.capacity() as u64;
                    let needs_realloc = self.sample_spec != Some(spec)
                        || self
                            .sample_buf
                            .as_ref()
                            .map_or(true, |b| b.capacity() < decoded.capacity());
                    if needs_realloc {
                        self.sample_buf = Some(SampleBuffer::<f32>::new(capacity, spec));
                        self.sample_spec = Some(spec);
                    }
                    let buf = self.sample_buf.as_mut().expect("sample_buf initialized");
                    buf.copy_interleaved_ref(decoded);
                    out.extend_from_slice(buf.samples());
                    return Ok(DecodeOutcome::Frames);
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    // Skip isolated corrupt MP3 frame and continue decoding.
                    continue;
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(AppError::UnsupportedOrCorruptAudio(format!(
                        "Failed to decode MP3 frame: {err}"
                    )));
                }
            }
        }
    }

    /// Seeks to `position_ms` and returns the actual stream position in milliseconds.
    pub fn seek(&mut self, position_ms: u64) -> Result<u64, AppError> {
        let clamped_ms = match self.duration_ms {
            Some(dur) if dur > 150 => position_ms.min(dur.saturating_sub(150)),
            Some(_) => 0,
            None => position_ms,
        };

        let seconds = clamped_ms / 1_000;
        let frac = ((clamped_ms % 1_000) as f64) / 1_000.0;
        let seek_target = SeekTo::Time {
            time: Time::new(seconds, frac),
            track_id: Some(self.track_id),
        };

        let seeked = match self.format.seek(SeekMode::Accurate, seek_target) {
            Ok(res) => res,
            Err(SymphoniaError::SeekError(_)) => self
                .format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time: Time::new(seconds, frac),
                        track_id: Some(self.track_id),
                    },
                )
                .map_err(|err| {
                    AppError::UnsupportedOrCorruptAudio(format!("Seek failed: {err}"))
                })?,
            Err(err) => {
                return Err(AppError::UnsupportedOrCorruptAudio(format!(
                    "Seek failed: {err}"
                )));
            }
        };

        self.decoder.reset();
        let actual_ms = if let Some(tb) = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)
            .and_then(|t| t.codec_params.time_base)
        {
            let t = tb.calc_time(seeked.actual_ts);
            t.seconds * 1_000 + ((t.frac * 1_000.0).round() as u64)
        } else {
            clamped_ms
        };

        Ok(actual_ms)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    /// Builds a valid silent MPEG-1 Layer III (128 kbps, 44.1 kHz, stereo) test MP3.
    pub(crate) fn write_test_mp3(path: &Path, frame_count: usize) {
        // Header: 0xFF 0xFB (MPEG-1, Layer III, no CRC), 0x90 (128 kbps, 44100 Hz), 0x00 (Stereo)
        // Frame size = 144 * 128000 / 44100 = 417 bytes.
        let mut frame = [0_u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;

        let mut file = File::create(path).expect("create test mp3");
        for _ in 0..frame_count {
            file.write_all(&frame).expect("write mp3 frame");
        }
    }

    fn temp_file(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("aurelis_test_{}_{name}", std::process::id()));
        p
    }

    #[test]
    fn decodes_valid_mp3_frames_and_reaches_eof() {
        let path = temp_file("valid.mp3");
        write_test_mp3(&path, 24);

        let mut decoder = Mp3Decoder::open(&path).expect("open valid mp3");
        assert_eq!(decoder.sample_rate(), 44_100);
        assert_eq!(decoder.channels(), 2);
        assert!(decoder.duration_ms().unwrap_or(0) > 200);

        let mut total_samples = 0_usize;
        let mut buf = Vec::new();
        while let DecodeOutcome::Frames = decoder.decode_next(&mut buf).expect("decode packet") {
            total_samples += buf.len();
        }
        assert!(total_samples > 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn seeks_forward_and_backward_in_mp3() {
        let path = temp_file("seek.mp3");
        write_test_mp3(&path, 80);

        let mut decoder = Mp3Decoder::open(&path).expect("open mp3");
        let dur = decoder.duration_ms().expect("duration");
        let mid = decoder.seek(dur / 2).expect("seek forward");
        assert!(mid > 0 && mid <= dur, "expected mid ({mid}) in (0, {dur}]");

        let mut buf = Vec::new();
        assert_eq!(
            decoder.decode_next(&mut buf).expect("decode after seek"),
            DecodeOutcome::Frames
        );

        let start = decoder.seek(0).expect("seek backward");
        assert!(start < mid, "expected start ({start}) < mid ({mid})");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_missing_non_mp3_and_corrupt_files() {
        let missing = temp_file("does_not_exist.mp3");
        assert!(matches!(
            Mp3Decoder::open(&missing),
            Err(AppError::FileNotFound(_))
        ));

        let wrong_ext = temp_file("not_audio.txt");
        std::fs::write(&wrong_ext, b"RIFF0000WAVE").unwrap();
        assert!(matches!(
            Mp3Decoder::open(&wrong_ext),
            Err(AppError::UnsupportedOrCorruptAudio(_))
        ));
        let _ = std::fs::remove_file(&wrong_ext);

        let corrupt = temp_file("corrupt.mp3");
        std::fs::write(&corrupt, b"not an mp3 stream at all").unwrap();
        assert!(matches!(
            Mp3Decoder::open(&corrupt),
            Err(AppError::UnsupportedOrCorruptAudio(_))
        ));
        let _ = std::fs::remove_file(&corrupt);
    }

    #[test]
    fn decodes_and_seeks_pcm_wav_file() {
        let path = temp_file("tone.wav");
        let sample_rate = 44_100_u32;
        let channels = 2_u16;
        let num_frames = 22_050_u32; // 0.5s
        let data_bytes = num_frames * u32::from(channels) * 2;

        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        wav.extend_from_slice(&(channels * 2).to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        wav.resize(44 + data_bytes as usize, 0);
        std::fs::write(&path, &wav).unwrap();

        let mut decoder = AudioDecoder::open(&path).expect("open wav");
        assert_eq!(decoder.sample_rate(), 44_100);
        assert_eq!(decoder.channels(), 2);
        assert_eq!(decoder.duration_ms(), Some(500));

        let mut buf = Vec::new();
        assert_eq!(
            decoder.decode_next(&mut buf).expect("decode wav"),
            DecodeOutcome::Frames
        );
        assert!(!buf.is_empty());
        let seeked = decoder.seek(250).expect("seek wav");
        assert!(seeked <= 500);
        let _ = std::fs::remove_file(&path);
    }
}
