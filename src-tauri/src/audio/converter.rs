/// Converts interleaved `f32` audio between channel counts and sample rates.
///
/// Uses linear interpolation when resampling is needed so playback speed and
/// pitch remain accurate when the Windows output stream rate differs from the
/// decoded MP3 sample rate.
pub fn convert_interleaved_f32(
    input: &[f32],
    in_channels: usize,
    in_rate: u32,
    out_channels: usize,
    out_rate: u32,
    out: &mut Vec<f32>,
) {
    out.clear();
    if input.is_empty() || in_channels == 0 || out_channels == 0 || in_rate == 0 || out_rate == 0 {
        return;
    }

    let in_frames = input.len() / in_channels;
    if in_frames == 0 {
        return;
    }

    if in_rate == out_rate {
        out.reserve(in_frames * out_channels);
        for frame_idx in 0..in_frames {
            let base = frame_idx * in_channels;
            push_mapped_frame(&input[base..base + in_channels], out_channels, out);
        }
        return;
    }

    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).ceil() as usize;
    out.reserve(out_frames * out_channels);

    let mut frame_scratch = Vec::with_capacity(in_channels);
    for out_idx in 0..out_frames {
        let src_pos = (out_idx as f64) * ratio;
        let idx0 = (src_pos.floor() as usize).min(in_frames - 1);
        let idx1 = (idx0 + 1).min(in_frames - 1);
        let frac = (src_pos - (idx0 as f64)) as f32;

        frame_scratch.clear();
        let base0 = idx0 * in_channels;
        let base1 = idx1 * in_channels;
        for ch in 0..in_channels {
            let s0 = input[base0 + ch];
            let s1 = input[base1 + ch];
            frame_scratch.push(s0 + (s1 - s0) * frac);
        }
        push_mapped_frame(&frame_scratch, out_channels, out);
    }
}

fn push_mapped_frame(in_frame: &[f32], out_channels: usize, out: &mut Vec<f32>) {
    let in_ch = in_frame.len();
    if in_ch == out_channels {
        out.extend_from_slice(in_frame);
    } else if in_ch == 1 && out_channels >= 2 {
        let mono = in_frame[0];
        for ch in 0..out_channels {
            out.push(if ch < 2 { mono } else { 0.0 });
        }
    } else if in_ch >= 2 && out_channels == 1 {
        let mixed = 0.5 * (in_frame[0] + in_frame[1]);
        out.push(mixed);
    } else {
        for ch in 0..out_channels {
            out.push(*in_frame.get(ch).unwrap_or(&0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_to_stereo_duplicates_channel() {
        let input = [0.25_f32, -0.5_f32];
        let mut out = Vec::new();
        convert_interleaved_f32(&input, 1, 44_100, 2, 44_100, &mut out);
        assert_eq!(out, vec![0.25, 0.25, -0.5, -0.5]);
    }

    #[test]
    fn stereo_to_mono_averages_channels() {
        let input = [0.8_f32, 0.2_f32, -0.4_f32, 0.4_f32];
        let mut out = Vec::new();
        convert_interleaved_f32(&input, 2, 48_000, 1, 48_000, &mut out);
        assert_eq!(out, vec![0.5, 0.0]);
    }

    #[test]
    fn resamples_44100_to_48000() {
        let input = vec![0.5_f32; 441 * 2];
        let mut out = Vec::new();
        convert_interleaved_f32(&input, 2, 44_100, 2, 48_000, &mut out);
        assert_eq!(out.len(), 480 * 2);
        assert!((out[0] - 0.5).abs() < 1e-5);
    }
}
