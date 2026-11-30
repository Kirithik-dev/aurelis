use serde::{Deserialize, Serialize};

use crate::domain::AirSettings;

/// Single normalized 3D hand landmark from MediaPipe (21 per hand).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandLandmark {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// Single webcam or phone hand frame forwarded to the Rust gesture state machine.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandFrameInput {
    pub landmarks: Vec<HandLandmark>,
    pub confidence: f32,
    pub timestamp_ms: u64,
    #[serde(default)]
    pub current_volume: Option<f32>,
}

/// High-level state of the one-hand volume gesture recognizer state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureState {
    HandLost,
    Neutral,
    PinchCandidate,
    PinchActive,
    Cooldown,
}

impl GestureState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HandLost => "hand_lost",
            Self::Neutral => "neutral",
            Self::PinchCandidate => "pinch_candidate",
            Self::PinchActive => "pinch_active",
            Self::Cooldown => "cooldown",
        }
    }
}

/// Validated playback command produced by the AIR state machine.
#[derive(Debug, Clone, PartialEq)]
pub enum RecognizedAirAction {
    SetVolume(f32),
}

#[derive(Debug, Clone, Default)]
pub struct GestureEvaluation {
    pub state: &'static str,
    pub hand_detected: bool,
    pub action: Option<RecognizedAirAction>,
    pub triggered_id: Option<&'static str>,
    pub triggered_label: Option<&'static str>,
    pub ignore_reason: Option<&'static str>,
}

/// Deterministic, hysteresis-guarded one-hand pinch volume state machine.
pub struct GestureEngine {
    state: GestureState,
    settings: AirSettings,
    state_entered_ms: u64,
    cooldown_until_ms: u64,
    smoothed_pinch_y: f32,
    anchor_pinch_y: f32,
    anchor_volume: f32,
    last_emitted_volume: f32,
    smoothed_center: Option<(f32, f32)>,
    candidate_frames: u32,
    last_seen_ms: u64,
}

impl Default for GestureEngine {
    fn default() -> Self {
        Self::new(AirSettings::default())
    }
}

impl GestureEngine {
    pub fn new(settings: AirSettings) -> Self {
        Self {
            state: GestureState::HandLost,
            settings,
            state_entered_ms: 0,
            cooldown_until_ms: 0,
            smoothed_pinch_y: 0.5,
            anchor_pinch_y: 0.5,
            anchor_volume: 0.5,
            last_emitted_volume: 0.5,
            smoothed_center: None,
            candidate_frames: 0,
            last_seen_ms: 0,
        }
    }

    pub fn update_settings(&mut self, settings: AirSettings) {
        self.settings = settings;
    }

    pub fn reset(&mut self) {
        self.state = GestureState::HandLost;
        self.state_entered_ms = 0;
        self.cooldown_until_ms = 0;
        self.smoothed_center = None;
        self.candidate_frames = 0;
    }

    pub fn current_state(&self) -> GestureState {
        self.state
    }

    /// Evaluates one landmark frame (or empty/missing landmarks) through the gesture state machine.
    pub fn process_frame(
        &mut self,
        input: &HandFrameInput,
        current_player_volume: f32,
    ) -> GestureEvaluation {
        let now = input.timestamp_ms;
        let sens = self.settings.sensitivity.clamp(0.1, 1.0);
        let min_conf = 0.72 - (sens * 0.22); // 0.50 .. 0.70

        if input.landmarks.len() != 21 || input.confidence < min_conf {
            return self.handle_hand_lost(now, "Low confidence or no hand in frame");
        }

        let lm = &input.landmarks;
        let palm_size = dist2d(lm[0], lm[9]);
        if !palm_size.is_finite() || palm_size < 0.055 {
            return self.handle_hand_lost(now, "Hand too small or occluded");
        }

        // Reject partially clipped hands near sensor edges.
        let key_indices = [0_usize, 4, 5, 8, 9, 12, 17, 20];
        let margin = 0.025;
        if key_indices.iter().any(|&i| {
            let p = lm[i];
            !p.x.is_finite()
                || !p.y.is_finite()
                || p.x < margin
                || p.x > (1.0 - margin)
                || p.y < margin
                || p.y > (1.0 - margin)
        }) {
            return self.handle_hand_lost(now, "Hand partially clipped at frame edge");
        }

        // Enforce calibrated active tracking region around wrist/palm centroid.
        let cx = (lm[0].x + lm[9].x) * 0.5;
        let cy = (lm[0].y + lm[9].y) * 0.5;
        let region_pad = 0.08;
        if cx < region_pad || cx > (1.0 - region_pad) || cy < region_pad || cy > (1.0 - region_pad)
        {
            return self.handle_hand_lost(now, "Hand outside calibrated tracking zone");
        }

        let motion_delta = match self.smoothed_center {
            Some((px, py)) => ((cx - px).hypot(cy - py)).max(0.0),
            None => 0.0,
        };
        let next_center = match self.smoothed_center {
            Some((px, py)) => (px * 0.65 + cx * 0.35, py * 0.65 + cy * 0.35),
            None => (cx, cy),
        };
        self.smoothed_center = Some(next_center);
        self.last_seen_ms = now;

        // Cooldown gate.
        if self.state == GestureState::Cooldown {
            if now < self.cooldown_until_ms {
                return GestureEvaluation {
                    state: self.state.as_str(),
                    hand_detected: true,
                    ignore_reason: Some("Cooldown active"),
                    ..Default::default()
                };
            }
            self.enter_state(GestureState::Neutral, now);
        }

        // Recover smoothly from HandLost to Neutral.
        if self.state == GestureState::HandLost {
            self.enter_state(GestureState::Neutral, now);
        }

        // Compute normalized finger posture metrics.
        let pinch_dist = dist2d(lm[4], lm[8]) / palm_size;
        let pinch_enter = 0.33 + sens * 0.08; // 0.34 .. 0.41
        let pinch_exit = pinch_enter + 0.14;

        let index_curled = is_curled(lm[0], lm[5], lm[8], palm_size);
        let middle_curled = is_curled(lm[0], lm[9], lm[12], palm_size);
        let ring_curled = is_curled(lm[0], lm[13], lm[16], palm_size);
        let pinky_curled = is_curled(lm[0], lm[17], lm[20], palm_size);

        let _index_ext = is_extended(lm[0], lm[6], lm[8], palm_size);
        let middle_ext = is_extended(lm[0], lm[10], lm[12], palm_size);
        let ring_ext = is_extended(lm[0], lm[14], lm[16], palm_size);
        let pinky_ext = is_extended(lm[0], lm[18], lm[20], palm_size);
        let thumb_ext = dist2d(lm[0], lm[4]) / palm_size > 1.08;

        let curled_count = [index_curled, middle_curled, ring_curled, pinky_curled]
            .into_iter()
            .filter(|&b| b)
            .count();

        let is_tight_fist = curled_count == 4 && dist2d(lm[4], lm[9]) / palm_size < 0.72;
        let is_pinch_pose =
            pinch_dist <= pinch_enter && (middle_ext || ring_ext || pinky_ext || !is_tight_fist);
        let _ = thumb_ext;

        let raw_pinch_y = (lm[4].y + lm[8].y) * 0.5;
        let active_vol = input.current_volume.unwrap_or(current_player_volume);

        // --- Active Pinch Volume Tracking ---
        if self.state == GestureState::PinchActive {
            if pinch_dist >= pinch_exit {
                self.enter_cooldown(now, 450);
                return GestureEvaluation {
                    state: self.state.as_str(),
                    hand_detected: true,
                    ..Default::default()
                };
            }
            self.smoothed_pinch_y = self.smoothed_pinch_y * 0.68 + raw_pinch_y * 0.32;
            let dy = self.anchor_pinch_y - self.smoothed_pinch_y;
            let deadzone = 0.025;
            if dy.abs() <= deadzone {
                return GestureEvaluation {
                    state: self.state.as_str(),
                    hand_detected: true,
                    ..Default::default()
                };
            }
            let effective_dy = dy - dy.signum() * deadzone;
            let span = self.settings.volume_span.clamp(0.14, 0.60);
            let target = (self.anchor_volume + (effective_dy / span)).clamp(0.0, 1.0);
            if (target - self.last_emitted_volume).abs() >= 0.015 {
                self.last_emitted_volume = target;
                let dir_label = if effective_dy > 0.0 {
                    "Volume Up (Pinch)"
                } else {
                    "Volume Down (Pinch)"
                };
                return GestureEvaluation {
                    state: self.state.as_str(),
                    hand_detected: true,
                    action: Some(RecognizedAirAction::SetVolume(target)),
                    triggered_id: Some("pinch_volume"),
                    triggered_label: Some(dir_label),
                    ignore_reason: None,
                };
            }
            return GestureEvaluation {
                state: self.state.as_str(),
                hand_detected: true,
                ..Default::default()
            };
        }

        // --- Pinch Candidate -> Confirmed Active ---
        if self.state == GestureState::PinchCandidate {
            if pinch_dist > pinch_exit {
                self.enter_state(GestureState::Neutral, now);
            } else {
                self.candidate_frames += 1;
                if self.candidate_frames >= 2 && now.saturating_sub(self.state_entered_ms) >= 90 {
                    self.anchor_pinch_y = raw_pinch_y;
                    self.smoothed_pinch_y = raw_pinch_y;
                    self.anchor_volume = active_vol;
                    self.last_emitted_volume = active_vol;
                    self.enter_state(GestureState::PinchActive, now);
                }
                return GestureEvaluation {
                    state: self.state.as_str(),
                    hand_detected: true,
                    ..Default::default()
                };
            }
        }

        // --- Neutral Transitions ---
        if is_pinch_pose && motion_delta < 0.09 {
            self.candidate_frames = 1;
            self.enter_state(GestureState::PinchCandidate, now);
        }

        GestureEvaluation {
            state: self.state.as_str(),
            hand_detected: true,
            ..Default::default()
        }
    }

    fn handle_hand_lost(&mut self, now: u64, reason: &'static str) -> GestureEvaluation {
        if self.state != GestureState::Cooldown || now >= self.cooldown_until_ms {
            self.state = GestureState::HandLost;
        }
        self.candidate_frames = 0;
        self.smoothed_center = None;
        GestureEvaluation {
            state: self.state.as_str(),
            hand_detected: false,
            ignore_reason: Some(reason),
            ..Default::default()
        }
    }

    fn enter_state(&mut self, next: GestureState, now: u64) {
        self.state = next;
        self.state_entered_ms = now;
    }

    fn enter_cooldown(&mut self, now: u64, duration_ms: u64) {
        self.state = GestureState::Cooldown;
        self.state_entered_ms = now;
        self.cooldown_until_ms = now.saturating_add(duration_ms);
        self.candidate_frames = 0;
    }
}

fn dist2d(a: HandLandmark, b: HandLandmark) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn is_curled(wrist: HandLandmark, mcp: HandLandmark, tip: HandLandmark, palm: f32) -> bool {
    let wrist_tip = dist2d(wrist, tip);
    let wrist_mcp = dist2d(wrist, mcp);
    let mcp_tip = dist2d(mcp, tip) / palm;
    wrist_tip <= wrist_mcp * 1.22 || mcp_tip < 0.52
}

fn is_extended(wrist: HandLandmark, pip: HandLandmark, tip: HandLandmark, palm: f32) -> bool {
    let wrist_tip = dist2d(wrist, tip);
    let wrist_pip = dist2d(wrist, pip);
    wrist_tip >= wrist_pip * 1.12 && (wrist_tip / palm) > 1.38
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lm(x: f32, y: f32) -> HandLandmark {
        HandLandmark { x, y, z: 0.0 }
    }

    /// Generates a synthetic 21-point upright hand centered near (cx, cy).
    fn synthetic_hand(
        cx: f32,
        cy: f32,
        pinched: bool,
        curled: bool,
        fist: bool,
    ) -> Vec<HandLandmark> {
        let mut pts = vec![lm(cx, cy + 0.14); 21]; // 0 = wrist
                                                   // Palm scale ~ 0.16 (0 -> 9)
        pts[0] = lm(cx, cy + 0.14);
        pts[1] = lm(cx - 0.04, cy + 0.10);
        pts[2] = lm(cx - 0.07, cy + 0.06);
        pts[3] = lm(cx - 0.09, cy + 0.02);

        pts[5] = lm(cx - 0.05, cy);
        pts[9] = lm(cx - 0.01, cy - 0.02);
        pts[13] = lm(cx + 0.03, cy);
        pts[17] = lm(cx + 0.07, cy + 0.02);

        if fist {
            // Tightly curled fingertips near palm center + thumb tucked across middle MCP
            pts[4] = lm(cx - 0.01, cy - 0.01);
            for (mcp, pip, dip, tip) in [
                (5, 6, 7, 8),
                (9, 10, 11, 12),
                (13, 14, 15, 16),
                (17, 18, 19, 20),
            ] {
                pts[pip] = lm(pts[mcp].x, pts[mcp].y - 0.03);
                pts[dip] = lm(pts[mcp].x, pts[mcp].y + 0.01);
                pts[tip] = lm(pts[mcp].x, pts[mcp].y + 0.03);
            }
            return pts;
        }

        if curled {
            // 4 fingers curled inward while thumb stays open (ready to unwrap)
            pts[4] = lm(cx - 0.15, cy + 0.01);
            for (mcp, pip, dip, tip) in [
                (5, 6, 7, 8),
                (9, 10, 11, 12),
                (13, 14, 15, 16),
                (17, 18, 19, 20),
            ] {
                pts[pip] = lm(pts[mcp].x, pts[mcp].y - 0.04);
                pts[dip] = lm(pts[mcp].x, pts[mcp].y + 0.01);
                pts[tip] = lm(pts[mcp].x, pts[mcp].y + 0.03);
            }
            return pts;
        }

        if pinched {
            pts[4] = lm(cx - 0.05, cy - 0.09);
            pts[6] = lm(cx - 0.05, cy - 0.05);
            pts[7] = lm(cx - 0.05, cy - 0.08);
            pts[8] = lm(cx - 0.05, cy - 0.10);
            for (mcp, pip, dip, tip) in [(9, 10, 11, 12), (13, 14, 15, 16), (17, 18, 19, 20)] {
                pts[pip] = lm(pts[mcp].x, pts[mcp].y - 0.07);
                pts[dip] = lm(pts[mcp].x, pts[mcp].y - 0.11);
                pts[tip] = lm(pts[mcp].x, pts[mcp].y - 0.14);
            }
            return pts;
        }

        // Open hand extended
        pts[4] = lm(cx - 0.16, cy);
        for (mcp, pip, dip, tip) in [
            (5, 6, 7, 8),
            (9, 10, 11, 12),
            (13, 14, 15, 16),
            (17, 18, 19, 20),
        ] {
            pts[pip] = lm(pts[mcp].x, pts[mcp].y - 0.07);
            pts[dip] = lm(pts[mcp].x, pts[mcp].y - 0.12);
            pts[tip] = lm(pts[mcp].x, pts[mcp].y - 0.16);
        }
        pts
    }

    #[test]
    fn pinch_vertical_movement_adjusts_volume_with_deadzone_and_smoothing() {
        let mut engine = GestureEngine::new(AirSettings::default());
        // Enter PinchCandidate -> PinchActive
        let _ = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.50, true, false, false),
                confidence: 0.95,
                timestamp_ms: 100,
                current_volume: Some(0.50),
            },
            0.50,
        );
        let res_active = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.50, true, false, false),
                confidence: 0.95,
                timestamp_ms: 210,
                current_volume: Some(0.50),
            },
            0.50,
        );
        assert_eq!(res_active.state, "pinch_active");
        assert!(res_active.action.is_none());

        // Tiny tremor inside deadzone does not move volume
        let tiny = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.495, true, false, false),
                confidence: 0.95,
                timestamp_ms: 280,
                current_volume: Some(0.50),
            },
            0.50,
        );
        assert!(tiny.action.is_none());

        // Clear upward move raises volume cleanly
        let mut raised = None;
        for step in 0..4 {
            let ev = engine.process_frame(
                &HandFrameInput {
                    landmarks: synthetic_hand(0.50, 0.36, true, false, false),
                    confidence: 0.95,
                    timestamp_ms: 350 + step * 60,
                    current_volume: None,
                },
                0.50,
            );
            if let Some(RecognizedAirAction::SetVolume(v)) = ev.action {
                raised = Some(v);
            }
        }
        assert!(raised.is_some_and(|v| v > 0.62));
    }

    #[test]
    fn non_volume_postures_never_trigger_actions() {
        let mut engine = GestureEngine::new(AirSettings::default());

        // Curl -> Unwrap does not trigger any action
        let c1 = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.50, false, true, false),
                confidence: 0.95,
                timestamp_ms: 1000,
                current_volume: None,
            },
            0.5,
        );
        assert!(c1.action.is_none());

        let unwrap = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.50, false, false, false),
                confidence: 0.95,
                timestamp_ms: 1200,
                current_volume: None,
            },
            0.5,
        );
        assert!(unwrap.action.is_none());

        // Closed fist hold does not trigger any action
        for ts in [2000_u64, 2400, 2900] {
            let ev = engine.process_frame(
                &HandFrameInput {
                    landmarks: synthetic_hand(0.50, 0.50, false, false, true),
                    confidence: 0.95,
                    timestamp_ms: ts,
                    current_volume: None,
                },
                0.5,
            );
            assert!(ev.action.is_none());
        }
    }

    #[test]
    fn partial_hand_and_low_confidence_never_trigger_accidental_actions() {
        let mut engine = GestureEngine::new(AirSettings::default());
        let clipped = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.01, 0.50, false, false, true),
                confidence: 0.95,
                timestamp_ms: 100,
                current_volume: None,
            },
            0.5,
        );
        assert!(!clipped.hand_detected);
        assert!(clipped.action.is_none());

        let low_conf = engine.process_frame(
            &HandFrameInput {
                landmarks: synthetic_hand(0.50, 0.50, false, false, true),
                confidence: 0.20,
                timestamp_ms: 200,
                current_volume: None,
            },
            0.5,
        );
        assert!(!low_conf.hand_detected);
        assert!(low_conf.action.is_none());
    }
}
