//! Global low-level keyboard hook on Windows for push-to-detect AIR activation
//! and global playback shortcuts / hardware media keys.
//!
//! Provides global KeyDown and KeyUp event interception across the entire OS,
//! allowing AURELIS AIR to detect hands only while the configured shortcut key
//! is actively held down (default: Left Ctrl), while also routing global playback
//! shortcuts and media keys (Play/Pause, Next Track, Prev Track, Volume Up/Down, Mute).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HHOOK, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

// Windows Virtual Key codes for Media Keys
pub const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
pub const VK_MEDIA_STOP: u32 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;
pub const VK_VOLUME_MUTE: u32 = 0xAD;
pub const VK_VOLUME_DOWN: u32 = 0xAE;
pub const VK_VOLUME_UP: u32 = 0xAF;

static TARGET_VK: AtomicU32 = AtomicU32::new(VK_LCONTROL as u32);
static IS_PRESSED: AtomicBool = AtomicBool::new(false);
// Remember the physical key that activated AIR.
static ACTIVE_PRESS_VK: AtomicU32 = AtomicU32::new(0);
static ACTIVE_PRESS_SCAN_CODE: AtomicU32 = AtomicU32::new(0);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);

// Global controls configuration virtual keys
static GLOBAL_CONTROLS_ENABLED: AtomicBool = AtomicBool::new(true);
static VK_PLAY_PAUSE: AtomicU32 = AtomicU32::new(VK_MEDIA_PLAY_PAUSE);
static VK_NEXT: AtomicU32 = AtomicU32::new(VK_MEDIA_NEXT_TRACK);
static VK_PREV: AtomicU32 = AtomicU32::new(VK_MEDIA_PREV_TRACK);
static VK_VOL_UP: AtomicU32 = AtomicU32::new(VK_VOLUME_UP);
static VK_VOL_DOWN: AtomicU32 = AtomicU32::new(VK_VOLUME_DOWN);
static VK_MUTE: AtomicU32 = AtomicU32::new(VK_VOLUME_MUTE);

// Diagnostics atomics
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD_ALIVE: AtomicBool = AtomicBool::new(false);
static LAST_VK_SEEN: AtomicU32 = AtomicU32::new(0);
static LAST_SCAN_CODE: AtomicU32 = AtomicU32::new(0);
static LAST_EVENT_KIND: AtomicU32 = AtomicU32::new(0); // 1 = down, 2 = up
static LAST_SHORTCUT_MATCHED: AtomicBool = AtomicBool::new(false);
static LAST_EMIT_OK: AtomicBool = AtomicBool::new(true);
static PRESS_COUNT: AtomicU32 = AtomicU32::new(0);

pub type AirEnabledCallback = Arc<dyn Fn() -> bool + Send + Sync>;
pub type PlaybackActionCallback = Arc<dyn Fn(&str) + Send + Sync>;

static APP_HANDLE: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
static AIR_ENABLED_REF: std::sync::OnceLock<AirEnabledCallback> = std::sync::OnceLock::new();
static PLAYBACK_ACTION_CALLBACK: std::sync::OnceLock<PlaybackActionCallback> =
    std::sync::OnceLock::new();

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutDiagnostics {
    pub hook_installed: bool,
    pub hook_thread_alive: bool,
    pub target_vk: u32,
    pub is_held: bool,
    pub last_vk_seen: u32,
    pub last_scan_code: u32,
    pub last_event_kind: String,
    pub last_shortcut_matched: bool,
    pub last_emit_ok: bool,
    pub press_count: u32,
}

pub fn get_shortcut_diagnostics() -> ShortcutDiagnostics {
    let kind_num = LAST_EVENT_KIND.load(Ordering::Relaxed);
    let kind_str = match kind_num {
        1 => "keydown",
        2 => "keyup",
        _ => "none",
    };
    ShortcutDiagnostics {
        hook_installed: HOOK_INSTALLED.load(Ordering::Relaxed),
        hook_thread_alive: HOOK_THREAD_ALIVE.load(Ordering::Relaxed),
        target_vk: TARGET_VK.load(Ordering::Relaxed),
        is_held: IS_PRESSED.load(Ordering::Relaxed),
        last_vk_seen: LAST_VK_SEEN.load(Ordering::Relaxed),
        last_scan_code: LAST_SCAN_CODE.load(Ordering::Relaxed),
        last_event_kind: kind_str.to_string(),
        last_shortcut_matched: LAST_SHORTCUT_MATCHED.load(Ordering::Relaxed),
        last_emit_ok: LAST_EMIT_OK.load(Ordering::Relaxed),
        press_count: PRESS_COUNT.load(Ordering::Relaxed),
    }
}

/// Maps common shortcut identifier strings to Windows Virtual Key codes.
pub fn parse_shortcut_to_vk(name: &str) -> Option<u32> {
    let clean = name.trim().to_lowercase().replace([' ', '_', '-'], "");
    match clean.as_str() {
        // Hardware media keys
        "mediaplaypause" | "playpause" => Some(VK_MEDIA_PLAY_PAUSE),
        "medianexttrack" | "nexttrack" | "medianext" => Some(VK_MEDIA_NEXT_TRACK),
        "mediaprevtrack" | "prevtrack" | "previous" | "prev" | "mediaprev" => {
            Some(VK_MEDIA_PREV_TRACK)
        }
        "mediastop" => Some(VK_MEDIA_STOP),
        "volumemute" | "mute" => Some(VK_VOLUME_MUTE),
        "volumedown" | "voldown" => Some(VK_VOLUME_DOWN),
        "volumeup" | "volup" => Some(VK_VOLUME_UP),

        // Control modifiers
        "rightcontrol" | "rcontrol" | "rctrl" | "rightctrl" => Some(VK_RCONTROL as u32),
        "leftcontrol" | "lcontrol" | "lctrl" | "leftctrl" => Some(VK_LCONTROL as u32),
        "control" | "ctrl" => Some(VK_CONTROL as u32),
        // Alt modifiers
        "rightalt" | "ralt" | "altgr" => Some(VK_RMENU as u32),
        "leftalt" | "lalt" => Some(VK_LMENU as u32),
        "alt" => Some(0x12),
        // Shift modifiers
        "rightshift" | "rshift" => Some(VK_RSHIFT as u32),
        "leftshift" | "lshift" => Some(VK_LSHIFT as u32),
        "shift" => Some(0x10),
        // Function keys F1-F12
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f5" => Some(0x74),
        "f6" => Some(0x75),
        "f7" => Some(0x76),
        "f8" => Some(0x77),
        "f9" => Some(0x78),
        "f10" => Some(0x79),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        // Letters A-Z
        "a" => Some(0x41),
        "b" => Some(0x42),
        "c" => Some(0x43),
        "d" => Some(0x44),
        "e" => Some(0x45),
        "f" => Some(0x46),
        "g" => Some(0x47),
        "h" => Some(0x48),
        "i" => Some(0x49),
        "j" => Some(0x4A),
        "k" => Some(0x4B),
        "l" => Some(0x4C),
        "m" => Some(0x4D),
        "n" => Some(0x4E),
        "o" => Some(0x4F),
        "p" => Some(0x50),
        "q" => Some(0x51),
        "r" => Some(0x52),
        "s" => Some(0x53),
        "t" => Some(0x54),
        "u" => Some(0x55),
        "v" => Some(0x56),
        "w" => Some(0x57),
        "x" => Some(0x58),
        "y" => Some(0x59),
        "z" => Some(0x5A),
        // Digits 0-9
        "0" => Some(0x30),
        "1" => Some(0x31),
        "2" => Some(0x32),
        "3" => Some(0x33),
        "4" => Some(0x34),
        "5" => Some(0x35),
        "6" => Some(0x36),
        "7" => Some(0x37),
        "8" => Some(0x38),
        "9" => Some(0x39),
        // Numpad 0-9 & operators
        "numpad0" => Some(0x60),
        "numpad1" => Some(0x61),
        "numpad2" => Some(0x62),
        "numpad3" => Some(0x63),
        "numpad4" => Some(0x64),
        "numpad5" => Some(0x65),
        "numpad6" => Some(0x66),
        "numpad7" => Some(0x67),
        "numpad8" => Some(0x68),
        "numpad9" => Some(0x69),
        "numpadmultiply" => Some(0x6A),
        "numpadadd" => Some(0x6B),
        "numpadsubtract" => Some(0x6D),
        "numpaddecimal" => Some(0x6E),
        "numpaddivide" => Some(0x6F),
        // Special keys
        "space" => Some(0x20),
        "delete" | "del" => Some(0x2E),
        "capslock" => Some(0x14),
        "tilde" | "`" => Some(0xC0),
        "semicolon" | ";" => Some(0xBA),
        "equals" | "=" => Some(0xBB),
        "comma" | "," => Some(0xBC),
        "minus" | "-" => Some(0xBD),
        "period" | "." => Some(0xBE),
        "slash" | "/" => Some(0xBF),
        "backslash" | "\\" => Some(0xDC),
        "bracketleft" | "[" => Some(0xDB),
        "bracketright" | "]" => Some(0xDD),
        "quote" | "'" => Some(0xDE),
        // Arrow keys
        "arrowleft" | "left" => Some(0x25),
        "arrowup" | "up" => Some(0x26),
        "arrowright" | "right" => Some(0x27),
        "arrowdown" | "down" => Some(0x28),
        _ => None,
    }
}

/// Sets the active target virtual key code for the global hook.
pub fn set_target_shortcut(name: &str) {
    if let Some(vk) = parse_shortcut_to_vk(name) {
        TARGET_VK.store(vk, Ordering::SeqCst);
    }
}

/// Updates configured global control shortcuts.
pub fn update_global_controls(settings: &crate::domain::GlobalControlsSettings) {
    GLOBAL_CONTROLS_ENABLED.store(settings.enabled, Ordering::SeqCst);
    if let Some(vk) = parse_shortcut_to_vk(&settings.play_pause) {
        VK_PLAY_PAUSE.store(vk, Ordering::SeqCst);
    }
    if let Some(vk) = parse_shortcut_to_vk(&settings.next_track) {
        VK_NEXT.store(vk, Ordering::SeqCst);
    }
    if let Some(vk) = parse_shortcut_to_vk(&settings.prev_track) {
        VK_PREV.store(vk, Ordering::SeqCst);
    }
    if let Some(vk) = parse_shortcut_to_vk(&settings.volume_up) {
        VK_VOL_UP.store(vk, Ordering::SeqCst);
    }
    if let Some(vk) = parse_shortcut_to_vk(&settings.volume_down) {
        VK_VOL_DOWN.store(vk, Ordering::SeqCst);
    }
    if let Some(vk) = parse_shortcut_to_vk(&settings.mute) {
        VK_MUTE.store(vk, Ordering::SeqCst);
    }
}

/// Sets callback for playback action triggers from global keys.
pub fn set_playback_callback(cb: Arc<dyn Fn(&str) + Send + Sync>) {
    let _ = PLAYBACK_ACTION_CALLBACK.set(cb);
}

/// Initializer for global shortcut listener.
pub fn init_global_shortcut_listener(
    app: AppHandle,
    is_air_enabled: Arc<dyn Fn() -> bool + Send + Sync>,
    initial_shortcut: &str,
    global_controls: &crate::domain::GlobalControlsSettings,
) -> Option<JoinHandle<()>> {
    set_target_shortcut(initial_shortcut);
    update_global_controls(global_controls);
    let _ = APP_HANDLE.set(app);
    let _ = AIR_ENABLED_REF.set(is_air_enabled);

    #[cfg(windows)]
    {
        let handle = thread::spawn(move || {
            run_windows_hook_loop();
        });
        Some(handle)
    }

    #[cfg(not(windows))]
    {
        None
    }
}

/// Shuts down the global keyboard hook loop cleanly.
pub fn stop_global_shortcut_listener() {
    #[cfg(windows)]
    {
        let thread_id = HOOK_THREAD_ID.load(Ordering::SeqCst);
        if thread_id != 0 {
            unsafe {
                PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
            }
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code >= 0 {
        let kbd = *(l_param as *const KbdLlHookStruct);
        let vk = kbd.vk_code;
        let scan_code = kbd.scan_code;
        LAST_VK_SEEN.store(vk, Ordering::Relaxed);
        LAST_SCAN_CODE.store(scan_code, Ordering::Relaxed);

        let is_down = (w_param as u32) == WM_KEYDOWN || (w_param as u32) == WM_SYSKEYDOWN;
        let is_up = (w_param as u32) == WM_KEYUP || (w_param as u32) == WM_SYSKEYUP;

        if is_down {
            LAST_EVENT_KIND.store(1, Ordering::Relaxed);
        } else if is_up {
            LAST_EVENT_KIND.store(2, Ordering::Relaxed);
        }

        // --- 1. Global Playback Controls & Media Keys ---
        if is_down && GLOBAL_CONTROLS_ENABLED.load(Ordering::Relaxed) {
            let mut triggered_action: Option<&'static str> = None;

            if vk == VK_PLAY_PAUSE.load(Ordering::Relaxed) || vk == VK_MEDIA_PLAY_PAUSE {
                triggered_action = Some("toggle_play_pause");
            } else if vk == VK_NEXT.load(Ordering::Relaxed) || vk == VK_MEDIA_NEXT_TRACK {
                triggered_action = Some("next_track");
            } else if vk == VK_PREV.load(Ordering::Relaxed) || vk == VK_MEDIA_PREV_TRACK {
                triggered_action = Some("prev_track");
            } else if vk == VK_VOL_UP.load(Ordering::Relaxed) || vk == VK_VOLUME_UP {
                triggered_action = Some("volume_up");
            } else if vk == VK_VOL_DOWN.load(Ordering::Relaxed) || vk == VK_VOLUME_DOWN {
                triggered_action = Some("volume_down");
            } else if vk == VK_MUTE.load(Ordering::Relaxed) || vk == VK_VOLUME_MUTE {
                triggered_action = Some("toggle_mute");
            }

            if let Some(act) = triggered_action {
                if let Some(cb) = PLAYBACK_ACTION_CALLBACK.get() {
                    cb(act);
                }
            }
        }

        // --- 2. Push-to-Detect AIR Activation Shortcut ---
        let target = TARGET_VK.load(Ordering::Relaxed);

        // Check if event matches target key or modifier variant
        // Windows WH_KEYBOARD_LL hook differentiates Left/Right Shift via scan code:
        // Left Shift = 0x2A (42), Right Shift = 0x36 (54).
        // Control and Alt differentiate via LLKHF_EXTENDED (flags & 1).
        let is_air_match = if target == (VK_RCONTROL as u32) {
            vk == (VK_RCONTROL as u32) || (vk == (VK_CONTROL as u32) && (kbd.flags & 1) != 0)
        } else if target == (VK_LCONTROL as u32) {
            vk == (VK_LCONTROL as u32) || (vk == (VK_CONTROL as u32) && (kbd.flags & 1) == 0)
        } else if target == (VK_RMENU as u32) {
            vk == (VK_RMENU as u32) || (vk == 0x12 && (kbd.flags & 1) != 0) // VK_MENU is 0x12
        } else if target == (VK_LMENU as u32) {
            vk == (VK_LMENU as u32) || (vk == 0x12 && (kbd.flags & 1) == 0)
        } else if target == (VK_RSHIFT as u32) {
            vk == (VK_RSHIFT as u32) || (vk == 0x10 && (scan_code == 0x36 || (kbd.flags & 1) != 0))
        } else if target == (VK_LSHIFT as u32) {
            vk == (VK_LSHIFT as u32) || (vk == 0x10 && (scan_code == 0x2A || scan_code == 0))
        } else {
            vk == target
        };

        LAST_SHORTCUT_MATCHED.store(is_air_match, Ordering::Relaxed);

        // AIR activation: remember the physical key that initiated detection.
        if is_down && is_air_match && !IS_PRESSED.load(Ordering::SeqCst) {
            let active = AIR_ENABLED_REF.get().map(|f| f()).unwrap_or(false);

            if active {
                ACTIVE_PRESS_VK.store(vk, Ordering::SeqCst);
                ACTIVE_PRESS_SCAN_CODE.store(scan_code, Ordering::SeqCst);
                IS_PRESSED.store(true, Ordering::SeqCst);

                let count = PRESS_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
                tracing::info!(
                    vk = format_args!("0x{:02X}", vk),
                    scan_code = format_args!("0x{:02X}", scan_code),
                    press_count = count,
                    "AIR shortcut pressed; emitting air://shortcut-pressed"
                );

                if let Some(app) = APP_HANDLE.get() {
                    if let Err(err) = app.emit("air://shortcut-pressed", ()) {
                        LAST_EMIT_OK.store(false, Ordering::Relaxed);
                        tracing::warn!(error = %err, "Failed to emit air://shortcut-pressed");
                    } else {
                        LAST_EMIT_OK.store(true, Ordering::Relaxed);
                    }
                }
            }
        }

        // Release is matched against the physical key that started activation,
        // not the currently configured shortcut.
        let is_active_key_up = is_up
            && IS_PRESSED.load(Ordering::SeqCst)
            && vk == ACTIVE_PRESS_VK.load(Ordering::SeqCst)
            && scan_code == ACTIVE_PRESS_SCAN_CODE.load(Ordering::SeqCst);

        if is_active_key_up {
            IS_PRESSED.store(false, Ordering::SeqCst);
            ACTIVE_PRESS_VK.store(0, Ordering::SeqCst);
            ACTIVE_PRESS_SCAN_CODE.store(0, Ordering::SeqCst);

            tracing::info!(
                vk = format_args!("0x{:02X}", vk),
                scan_code = format_args!("0x{:02X}", scan_code),
                "AIR shortcut released; emitting air://shortcut-released"
            );

            if let Some(app) = APP_HANDLE.get() {
                if let Err(err) = app.emit("air://shortcut-released", ()) {
                    LAST_EMIT_OK.store(false, Ordering::Relaxed);
                    tracing::warn!(error = %err, "Failed to emit air://shortcut-released");
                } else {
                    LAST_EMIT_OK.store(true, Ordering::Relaxed);
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
}

#[cfg(windows)]
fn run_windows_hook_loop() {
    unsafe {
        let thread_id = windows_sys::Win32::System::Threading::GetCurrentThreadId();
        HOOK_THREAD_ID.store(thread_id, Ordering::SeqCst);

        HOOK_THREAD_ALIVE.store(true, Ordering::SeqCst);
        let hook: HHOOK = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(low_level_keyboard_proc),
            std::ptr::null_mut() as HINSTANCE,
            0,
        );

        if hook.is_null() {
            HOOK_INSTALLED.store(false, Ordering::SeqCst);
            HOOK_THREAD_ALIVE.store(false, Ordering::SeqCst);
            tracing::warn!("Failed to install low-level keyboard hook for push-to-detect");
            return;
        }

        HOOK_INSTALLED.store(true, Ordering::SeqCst);
        tracing::info!("Low-level keyboard hook installed for AURELIS AIR");

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(hook);
        HOOK_INSTALLED.store(false, Ordering::SeqCst);
        HOOK_THREAD_ALIVE.store(false, Ordering::SeqCst);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    }
}
