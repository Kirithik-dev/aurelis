use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::air::gesture::{GestureEngine, HandFrameInput, RecognizedAirAction};
use crate::air::repository::AirDeviceRepository;
use crate::air::server::{
    render_qr_svg, ActivePairingCode, AirHttpsServer, PhoneCommandSink, PhoneGesturePayload,
    PAIRING_TTL_SECS,
};
use crate::database::Database;
use crate::domain::{AirPairedDeviceInfo, AirPairingSessionInfo, AirRuntimeStatus, AirSettings};
use crate::errors::AppError;
use crate::services::{LibraryService, PlaybackService};

const PLAYBACK_DISPATCH_CAPACITY: usize = 16;

#[derive(Debug, Clone)]
enum PlaybackDispatch {
    Action(RecognizedAirAction),
    Shutdown,
}

struct AirInner {
    settings: AirSettings,
    engine: GestureEngine,
    camera_status: String,
    camera_error: Option<String>,
    hand_detected: bool,
    recognizer_state: String,
    last_gesture: Option<String>,
    last_gesture_label: Option<String>,
    last_frame_instant: Option<Instant>,
    inference_fps: f32,
    phone_connected: bool,
    active_phone_device_id: Option<String>,
    pairing_info: Option<AirPairingSessionInfo>,
    pairing_code_expires_at: Option<Instant>,
    server: Option<AirHttpsServer>,
    detection_active: bool,
}

/// Manages AURELIS AIR lifecycle, isolated playback command channel, camera states, and phone pairing.
pub struct AirService {
    inner: Arc<Mutex<AirInner>>,
    pairing_slot: Arc<Mutex<Option<ActivePairingCode>>>,
    device_repo: AirDeviceRepository,
    cert_dir: PathBuf,
    frontend_roots: Vec<PathBuf>,
    dispatch_tx: SyncSender<PlaybackDispatch>,
    dispatch_thread: Mutex<Option<JoinHandle<()>>>,
    app_handle: Mutex<Option<AppHandle>>,
}

impl AirService {
    pub fn new(
        db: Database,
        cert_dir: PathBuf,
        frontend_roots: Vec<PathBuf>,
        initial_settings: AirSettings,
        playback_service: Arc<PlaybackService>,
        library_service: Arc<LibraryService>,
    ) -> Arc<Self> {
        let (tx, rx) = sync_channel::<PlaybackDispatch>(PLAYBACK_DISPATCH_CAPACITY);
        let pb = Arc::clone(&playback_service);
        let _ = library_service;

        let handle = std::thread::Builder::new()
            .name("aurelis-air-playback".into())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        PlaybackDispatch::Shutdown => break,
                        PlaybackDispatch::Action(act) => match act {
                            RecognizedAirAction::SetVolume(v) => {
                                let _ = pb.set_volume(v);
                            }
                        },
                    }
                }
            })
            .expect("failed to spawn AURELIS AIR playback dispatch thread");

        // Enforce AIR disabled on startup so camera is never activated automatically.
        let mut boot_settings = initial_settings;
        boot_settings.enabled = false;

        Arc::new(Self {
            inner: Arc::new(Mutex::new(AirInner {
                engine: GestureEngine::new(boot_settings.clone()),
                settings: boot_settings,
                camera_status: "idle".to_string(),
                camera_error: None,
                hand_detected: false,
                recognizer_state: "hand_lost".to_string(),
                last_gesture: None,
                last_gesture_label: None,
                last_frame_instant: None,
                inference_fps: 0.0,
                phone_connected: false,
                active_phone_device_id: None,
                pairing_info: None,
                pairing_code_expires_at: None,
                server: None,
                detection_active: false,
            })),
            pairing_slot: Arc::new(Mutex::new(None)),
            device_repo: AirDeviceRepository::new(db),
            cert_dir,
            frontend_roots,
            dispatch_tx: tx,
            dispatch_thread: Mutex::new(Some(handle)),
            app_handle: Mutex::new(None),
        })
    }

    pub fn bind_app_handle(&self, handle: AppHandle) {
        if let Ok(mut guard) = self.app_handle.lock() {
            *guard = Some(handle);
        }
    }

    pub fn get_status(&self) -> Result<AirRuntimeStatus, AppError> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;

        // Expire pairing code cleanly if TTL elapsed
        if let Some(exp) = inner.pairing_code_expires_at {
            if Instant::now() >= exp {
                inner.pairing_info = None;
                inner.pairing_code_expires_at = None;
                if let Ok(mut slot) = self.pairing_slot.lock() {
                    *slot = None;
                }
            } else if let Some(ref mut p) = inner.pairing_info {
                p.expires_in_secs = exp.saturating_duration_since(Instant::now()).as_secs();
            }
        }

        let mut paired = self.device_repo.get_latest_device().ok().flatten();
        if let Some(ref mut dev) = paired {
            dev.is_connected = inner.phone_connected
                && inner.active_phone_device_id.as_deref() == Some(dev.device_id.as_str());
        }

        Ok(AirRuntimeStatus {
            settings: inner.settings.clone(),
            active: inner.settings.enabled,
            active_mode: inner.settings.camera_mode.clone(),
            camera_status: inner.camera_status.clone(),
            camera_error: inner.camera_error.clone(),
            hand_detected: inner.hand_detected,
            recognizer_state: inner.recognizer_state.clone(),
            last_gesture: inner.last_gesture.clone(),
            last_gesture_label: inner.last_gesture_label.clone(),
            paired_device: paired,
            phone_connected: inner.phone_connected,
            pairing_session: inner.pairing_info.clone(),
            inference_fps: inner.inference_fps,
            detection_active: inner.detection_active,
        })
    }

    pub fn update_settings(
        self: &Arc<Self>,
        next: AirSettings,
    ) -> Result<AirRuntimeStatus, AppError> {
        let should_stop_phone;
        let should_start_phone_listener;
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            let mode_changed = inner.settings.camera_mode != next.camera_mode;
            let disabled = !next.enabled;
            should_stop_phone = disabled || mode_changed;

            inner.settings = next.clone();
            inner.engine.update_settings(next.clone());
            crate::air::shortcut::set_target_shortcut(&next.activation_shortcut);

            if disabled {
                inner.camera_status = "idle".to_string();
                inner.camera_error = None;
                inner.hand_detected = false;
                inner.recognizer_state = "hand_lost".to_string();
                inner.inference_fps = 0.0;
                inner.phone_connected = false;
                inner.active_phone_device_id = None;
                inner.engine.reset();
                should_start_phone_listener = false;
            } else if mode_changed {
                inner.engine.reset();
                inner.hand_detected = false;
                inner.camera_error = None;
                if next.camera_mode == "webcam" {
                    inner.phone_connected = false;
                    inner.active_phone_device_id = None;
                    inner.camera_status = "requesting".to_string();
                    should_start_phone_listener = false;
                } else {
                    inner.camera_status = "idle".to_string();
                    should_start_phone_listener = inner.server.is_none();
                }
            } else if next.enabled && next.camera_mode == "webcam" && inner.camera_status == "idle"
            {
                inner.camera_status = "requesting".to_string();
                should_start_phone_listener = false;
            } else {
                should_start_phone_listener =
                    next.enabled && next.camera_mode == "phone" && inner.server.is_none();
            }
        }

        if should_stop_phone {
            self.stop_phone_server();
        }

        if should_start_phone_listener
            && self
                .device_repo
                .get_latest_device()
                .ok()
                .flatten()
                .is_some()
        {
            let sink: Arc<dyn PhoneCommandSink> = Arc::clone(self) as Arc<dyn PhoneCommandSink>;
            let server = AirHttpsServer::start(
                &self.cert_dir,
                self.frontend_roots.clone(),
                self.device_repo.clone(),
                Arc::clone(&self.pairing_slot),
                sink,
            )?;
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            if inner.settings.enabled
                && inner.settings.camera_mode == "phone"
                && inner.server.is_none()
            {
                inner.server = Some(server);
                inner.camera_status = "phone_waiting".to_string();
                inner.camera_error = None;
            } else {
                server.shutdown();
            }
        }

        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn set_webcam_status(
        &self,
        status: String,
        error: Option<String>,
    ) -> Result<AirRuntimeStatus, AppError> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            inner.camera_status = status;
            inner.camera_error = error;
            if inner.camera_status != "active" {
                inner.hand_detected = false;
                inner.inference_fps = 0.0;
                inner.engine.reset();
            }
        }
        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn process_webcam_landmarks(
        &self,
        frame: HandFrameInput,
        current_player_volume: f32,
    ) -> Result<AirRuntimeStatus, AppError> {
        let eval = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;

            if !inner.settings.enabled || inner.settings.camera_mode != "webcam" {
                return Err(AppError::InvalidInput(
                    "AIR webcam tracking is not enabled.".into(),
                ));
            }
            if !inner.detection_active {
                return Err(AppError::InvalidInput(
                    "AIR push-to-detect is not active.".into(),
                ));
            }

            let now_inst = Instant::now();
            if let Some(prev) = inner.last_frame_instant {
                let dt = now_inst.duration_since(prev).as_secs_f32();
                if dt > 0.001 && dt < 2.0 {
                    let inst_fps = 1.0 / dt;
                    inner.inference_fps = inner.inference_fps * 0.7 + inst_fps * 0.3;
                }
            }
            inner.last_frame_instant = Some(now_inst);

            let res = inner.engine.process_frame(&frame, current_player_volume);
            inner.hand_detected = res.hand_detected;
            inner.recognizer_state = res.state.to_string();
            if let (Some(id), Some(lbl)) = (res.triggered_id, res.triggered_label) {
                inner.last_gesture = Some(id.to_string());
                inner.last_gesture_label = Some(lbl.to_string());
            }
            res
        };

        if let Some(action) = eval.action {
            let _ = self.dispatch_tx.try_send(PlaybackDispatch::Action(action));
        }

        self.get_status()
    }

    pub fn set_detection_active(&self, active: bool) -> Result<AirRuntimeStatus, AppError> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            inner.detection_active = active;
            if !active {
                inner.hand_detected = false;
                inner.recognizer_state = "standby".to_string();
                inner.last_gesture = None;
                inner.last_gesture_label = None;
                inner.engine.reset();
            }
        }
        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn reset_gesture_feedback(&self) -> Result<AirRuntimeStatus, AppError> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            inner.last_gesture = None;
            inner.last_gesture_label = None;
            inner.engine.reset();
        }
        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn start_phone_pairing(self: &Arc<Self>) -> Result<AirRuntimeStatus, AppError> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            if inner.settings.camera_mode != "phone" {
                inner.settings.camera_mode = "phone".to_string();
            }
            if inner.server.is_none() {
                let sink: Arc<dyn PhoneCommandSink> = Arc::clone(self) as Arc<dyn PhoneCommandSink>;
                let server = AirHttpsServer::start(
                    &self.cert_dir,
                    self.frontend_roots.clone(),
                    self.device_repo.clone(),
                    Arc::clone(&self.pairing_slot),
                    sink,
                )?;
                inner.server = Some(server);
            }

            let (lan_ip, https_port, http_port, cert_fingerprint) = {
                let srv = inner
                    .server
                    .as_ref()
                    .ok_or_else(|| AppError::Internal("Phone server unavailable.".into()))?;
                (
                    srv.lan_ip.clone(),
                    srv.https_port,
                    srv.http_port,
                    srv.cert_fingerprint.clone(),
                )
            };

            let pairing_code = format!(
                "{:06X}-{}",
                (Uuid::new_v4().as_u128() & 0xFF_FFFF) as u32,
                Uuid::new_v4().simple()
            );
            let pairing_url = format!(
                "https://{}:{}/companion?code={}",
                lan_ip, https_port, pairing_code
            );
            let ca_cert_url = format!("http://{}:{}/setup", lan_ip, http_port);
            let qr_svg = render_qr_svg(&pairing_url)?;
            let expires_at = Instant::now() + Duration::from_secs(PAIRING_TTL_SECS);

            if let Ok(mut slot) = self.pairing_slot.lock() {
                *slot = Some(ActivePairingCode {
                    code: pairing_code.clone(),
                    expires_at,
                });
            }

            inner.camera_status = "pairing".to_string();
            inner.camera_error = None;
            inner.pairing_code_expires_at = Some(expires_at);
            inner.pairing_info = Some(AirPairingSessionInfo {
                pairing_url,
                ca_cert_url,
                qr_svg,
                pairing_code_hint: pairing_code[..6].to_string(),
                expires_in_secs: PAIRING_TTL_SECS,
                cert_fingerprint,
                lan_ip,
                https_port,
            });
        }

        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn disconnect_phone(&self) -> Result<AirRuntimeStatus, AppError> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            inner.phone_connected = false;
            inner.active_phone_device_id = None;
            inner.hand_detected = false;
            inner.camera_status = "idle".to_string();
        }
        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn forget_paired_phone(&self) -> Result<AirRuntimeStatus, AppError> {
        self.device_repo.forget_all()?;
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("AIR runtime lock poisoned.".into()))?;
            inner.phone_connected = false;
            inner.active_phone_device_id = None;
            inner.hand_detected = false;
            inner.camera_status = "idle".to_string();
            inner.pairing_info = None;
            inner.pairing_code_expires_at = None;
        }
        if let Ok(mut slot) = self.pairing_slot.lock() {
            *slot = None;
        }
        let snap = self.get_status()?;
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn list_paired_device(&self) -> Result<Option<AirPairedDeviceInfo>, AppError> {
        self.device_repo.get_latest_device()
    }

    fn stop_phone_server(&self) {
        let taken = if let Ok(mut inner) = self.inner.lock() {
            inner.pairing_info = None;
            inner.pairing_code_expires_at = None;
            inner.phone_connected = false;
            inner.active_phone_device_id = None;
            inner.server.take()
        } else {
            None
        };
        if let Ok(mut slot) = self.pairing_slot.lock() {
            *slot = None;
        }
        if let Some(srv) = taken {
            srv.shutdown();
        }
    }

    fn emit_status(&self, snap: &AirRuntimeStatus) {
        if let Ok(guard) = self.app_handle.lock() {
            if let Some(app) = guard.as_ref() {
                let _ = app.emit("air://status-changed", snap);
            }
        }
    }

    pub fn shutdown(&self) {
        crate::air::shortcut::stop_global_shortcut_listener();
        self.stop_phone_server();
        let _ = self.dispatch_tx.try_send(PlaybackDispatch::Shutdown);
        if let Ok(mut guard) = self.dispatch_thread.lock() {
            if let Some(h) = guard.take() {
                let _ = h.join();
            }
        }
    }
}

impl PhoneCommandSink for AirService {
    fn handle_pair_success(&self, device_id: String, _device_name: String) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.settings.enabled = true;
            inner.settings.camera_mode = "phone".to_string();
            inner.phone_connected = true;
            inner.active_phone_device_id = Some(device_id);
            inner.camera_status = "connected".to_string();
            inner.camera_error = None;
            inner.pairing_info = None;
            inner.pairing_code_expires_at = None;
        }
        if let Ok(snap) = self.get_status() {
            self.emit_status(&snap);
        }
    }

    fn handle_reconnect_probe(&self, device_id: &str, _device_name: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.settings.enabled = true;
            inner.settings.camera_mode = "phone".to_string();
            inner.phone_connected = true;
            inner.active_phone_device_id = Some(device_id.to_string());
            inner.camera_status = "connected".to_string();
            inner.camera_error = None;
        }
        if let Ok(snap) = self.get_status() {
            self.emit_status(&snap);
        }
    }

    fn handle_phone_gesture(
        &self,
        device_id: &str,
        _device_name: &str,
        payload: PhoneGesturePayload,
    ) -> Result<(), &'static str> {
        let maybe_action = {
            let mut inner = self.inner.lock().map_err(|_| "AIR state unavailable")?;
            if !inner.settings.enabled || inner.settings.camera_mode != "phone" {
                return Err("Phone camera mode is currently disabled.");
            }

            inner.phone_connected = true;
            inner.active_phone_device_id = Some(device_id.to_string());
            inner.camera_status = "connected".to_string();
            inner.hand_detected = payload.hand_detected;
            if let Some(st) = payload.state {
                inner.recognizer_state = st;
            }

            match payload.action.as_deref() {
                Some("set_volume") => {
                    let vol = payload.volume.unwrap_or(0.85).clamp(0.0, 1.0);
                    inner.last_gesture = Some("pinch_volume".to_string());
                    inner.last_gesture_label = payload
                        .label
                        .or_else(|| Some("Volume Control (Pinch)".to_string()));
                    Some(RecognizedAirAction::SetVolume(vol))
                }
                _ => None,
            }
        };

        if let Some(act) = maybe_action {
            let _ = self.dispatch_tx.try_send(PlaybackDispatch::Action(act));
        }

        if let Ok(snap) = self.get_status() {
            self.emit_status(&snap);
        }
        Ok(())
    }

    fn handle_phone_disconnect(&self, _device_id: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.phone_connected = false;
            inner.active_phone_device_id = None;
            inner.hand_detected = false;
            inner.camera_status = "idle".to_string();
        }
        if let Ok(snap) = self.get_status() {
            self.emit_status(&snap);
        }
    }

    fn is_detection_active(&self) -> bool {
        self.inner
            .lock()
            .map(|inner| inner.detection_active)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::gesture::HandLandmark;
    use crate::audio::decoder::tests::write_test_mp3;
    use crate::audio::output::tests::SimulatedOutput;
    use crate::domain::PlaybackStatus;
    use crate::playback::PlaybackController;

    fn make_test_env(
        suffix: &str,
        initial_air: AirSettings,
    ) -> (PathBuf, Arc<PlaybackService>, Arc<AirService>) {
        let dir =
            std::env::temp_dir().join(format!("aurelis_air_svc_{}_{}", suffix, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let db = Database::open_in_memory().expect("open in-memory db");
        let ctrl = PlaybackController::with_output_factory(
            Box::new(|volume, muted| {
                let (out, prod) = SimulatedOutput::new(44_100, 2, volume, muted);
                Ok((Box::new(out), prod))
            }),
            None,
        );
        let p1 = dir.join("t1.mp3");
        let p2 = dir.join("t2.mp3");
        write_test_mp3(&p1, 200);
        write_test_mp3(&p2, 200);
        ctrl.play_in_context(
            vec![
                ("t1".to_string(), p1.display().to_string()),
                ("t2".to_string(), p2.display().to_string()),
            ],
            "t1",
        )
        .expect("start playback context");

        let playback = Arc::new(PlaybackService::with_controller(ctrl));
        let library = Arc::new(LibraryService::new(db.clone(), dir.join("art")));
        let air = AirService::new(
            db,
            dir.join("certs"),
            vec![],
            initial_air,
            Arc::clone(&playback),
            library,
        );
        (dir, playback, air)
    }

    fn base_open_hand(y_offset: f32) -> Vec<HandLandmark> {
        vec![
            HandLandmark {
                x: 0.50,
                y: 0.68 + y_offset,
                z: 0.0,
            }, // 0 wrist
            HandLandmark {
                x: 0.43,
                y: 0.62 + y_offset,
                z: 0.0,
            }, // 1 thumb cmc
            HandLandmark {
                x: 0.38,
                y: 0.56 + y_offset,
                z: 0.0,
            }, // 2 thumb mcp
            HandLandmark {
                x: 0.34,
                y: 0.50 + y_offset,
                z: 0.0,
            }, // 3 thumb ip
            HandLandmark {
                x: 0.31,
                y: 0.44 + y_offset,
                z: 0.0,
            }, // 4 thumb tip
            HandLandmark {
                x: 0.44,
                y: 0.48 + y_offset,
                z: 0.0,
            }, // 5 index mcp
            HandLandmark {
                x: 0.44,
                y: 0.39 + y_offset,
                z: 0.0,
            }, // 6 index pip
            HandLandmark {
                x: 0.44,
                y: 0.32 + y_offset,
                z: 0.0,
            }, // 7 index dip
            HandLandmark {
                x: 0.44,
                y: 0.25 + y_offset,
                z: 0.0,
            }, // 8 index tip
            HandLandmark {
                x: 0.50,
                y: 0.46 + y_offset,
                z: 0.0,
            }, // 9 middle mcp
            HandLandmark {
                x: 0.50,
                y: 0.37 + y_offset,
                z: 0.0,
            }, // 10 middle pip
            HandLandmark {
                x: 0.50,
                y: 0.29 + y_offset,
                z: 0.0,
            }, // 11 middle dip
            HandLandmark {
                x: 0.50,
                y: 0.22 + y_offset,
                z: 0.0,
            }, // 12 middle tip
            HandLandmark {
                x: 0.56,
                y: 0.48 + y_offset,
                z: 0.0,
            }, // 13 ring mcp
            HandLandmark {
                x: 0.56,
                y: 0.39 + y_offset,
                z: 0.0,
            }, // 14 ring pip
            HandLandmark {
                x: 0.56,
                y: 0.32 + y_offset,
                z: 0.0,
            }, // 15 ring dip
            HandLandmark {
                x: 0.56,
                y: 0.26 + y_offset,
                z: 0.0,
            }, // 16 ring tip
            HandLandmark {
                x: 0.61,
                y: 0.51 + y_offset,
                z: 0.0,
            }, // 17 pinky mcp
            HandLandmark {
                x: 0.62,
                y: 0.44 + y_offset,
                z: 0.0,
            }, // 18 pinky pip
            HandLandmark {
                x: 0.63,
                y: 0.38 + y_offset,
                z: 0.0,
            }, // 19 pinky dip
            HandLandmark {
                x: 0.64,
                y: 0.33 + y_offset,
                z: 0.0,
            }, // 20 pinky tip
        ]
    }

    fn pinch_hand(y_offset: f32) -> Vec<HandLandmark> {
        let mut lm = base_open_hand(y_offset);
        lm[4] = HandLandmark {
            x: 0.45,
            y: 0.35 + y_offset,
            z: 0.0,
        };
        lm[8] = HandLandmark {
            x: 0.46,
            y: 0.36 + y_offset,
            z: 0.0,
        };
        lm
    }

    fn curl_hand() -> Vec<HandLandmark> {
        let mut lm = base_open_hand(0.0);
        for &(mcp, tip) in &[(5, 8), (9, 12), (13, 16), (17, 20)] {
            lm[tip] = HandLandmark {
                x: lm[mcp].x,
                y: lm[mcp].y + 0.06,
                z: 0.0,
            };
        }
        lm
    }

    #[test]
    fn startup_forces_disabled_and_rejects_frames_until_enabled() {
        let initial = AirSettings {
            enabled: true,
            ..AirSettings::default()
        };
        let (dir, _pb, air) = make_test_env("startup", initial);

        let st = air.get_status().unwrap();
        assert!(!st.active);
        assert_eq!(st.camera_status, "idle");

        let res = air.process_webcam_landmarks(
            HandFrameInput {
                landmarks: base_open_hand(0.0),
                confidence: 0.9,
                timestamp_ms: 100,
                current_volume: Some(0.5),
            },
            0.5,
        );
        assert!(res.is_err());

        air.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn webcam_pinch_volume_dispatches_to_playback_and_ignores_other_postures() {
        let (dir, pb, air) = make_test_env("gestures", AirSettings::default());
        let mut settings = air.get_status().unwrap().settings;
        settings.enabled = true;
        settings.camera_mode = "webcam".to_string();
        settings.cooldown_ms = 400;
        let st = air.update_settings(settings).unwrap();
        assert!(st.active);
        assert_eq!(st.camera_status, "requesting");
        air.set_detection_active(true).unwrap();

        // Open palm and curl->unwrap must NOT pause or skip tracks.
        for ts in [100_u64, 400, 800] {
            let _ = air
                .process_webcam_landmarks(
                    HandFrameInput {
                        landmarks: base_open_hand(0.0),
                        confidence: 0.95,
                        timestamp_ms: ts,
                        current_volume: Some(0.5),
                    },
                    0.5,
                )
                .unwrap();
        }
        let _ = air
            .process_webcam_landmarks(
                HandFrameInput {
                    landmarks: curl_hand(),
                    confidence: 0.95,
                    timestamp_ms: 1000,
                    current_volume: Some(0.5),
                },
                0.5,
            )
            .unwrap();
        let _ = air
            .process_webcam_landmarks(
                HandFrameInput {
                    landmarks: base_open_hand(0.0),
                    confidence: 0.95,
                    timestamp_ms: 1200,
                    current_volume: Some(0.5),
                },
                0.5,
            )
            .unwrap();
        std::thread::sleep(Duration::from_millis(80));
        let snap = pb.get_state().unwrap();
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert_eq!(snap.current_track_id.as_deref(), Some("t1"));

        // Pinch + move upward raises volume through PlaybackService.
        for (ts, y) in [(1600_u64, 0.0_f32), (1720, 0.0), (1840, -0.18)] {
            let _ = air
                .process_webcam_landmarks(
                    HandFrameInput {
                        landmarks: pinch_hand(y),
                        confidence: 0.95,
                        timestamp_ms: ts,
                        current_volume: Some(0.5),
                    },
                    0.5,
                )
                .unwrap();
        }
        std::thread::sleep(Duration::from_millis(80));
        assert!(pb.get_state().unwrap().volume > 0.55);

        // Pinch + move downward lowers volume.
        let low = air
            .process_webcam_landmarks(
                HandFrameInput {
                    landmarks: pinch_hand(0.22),
                    confidence: 0.95,
                    timestamp_ms: 1960,
                    current_volume: Some(0.5),
                },
                0.5,
            )
            .unwrap();
        assert_eq!(low.last_gesture.as_deref(), Some("pinch_volume"));
        std::thread::sleep(Duration::from_millis(80));
        assert!(pb.get_state().unwrap().volume < 0.55);

        air.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phone_pairing_switch_to_webcam_and_disable_cleanly_teardown_listener() {
        let (dir, _pb, air) = make_test_env("phone_lifecycle", AirSettings::default());
        let st = air.start_phone_pairing().unwrap();
        assert!(st.pairing_session.is_some());
        let sess = st.pairing_session.unwrap();
        assert!(sess.qr_svg.contains("<svg"));
        assert!(sess.pairing_url.starts_with("https://"));
        assert!(sess.ca_cert_url.starts_with("http://"));

        // Switching to webcam mode clears pairing session & stops phone listener.
        let mut s = st.settings;
        s.enabled = true;
        s.camera_mode = "webcam".to_string();
        let sw = air.update_settings(s.clone()).unwrap();
        assert!(sw.pairing_session.is_none());
        assert_eq!(sw.active_mode, "webcam");

        // Disabling resets active flag and telemetry.
        s.enabled = false;
        let off = air.update_settings(s).unwrap();
        assert!(!off.active);
        assert_eq!(off.camera_status, "idle");

        air.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
