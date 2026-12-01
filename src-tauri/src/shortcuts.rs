//! Global low-level keyboard hook on Windows for playback shortcuts and hardware media keys.
//!
//! Routes global playback shortcuts and hardware media keys
//! (Play/Pause, Next Track, Prev Track, Volume Up/Down, Mute) to the playback controller.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HHOOK, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct KbdLlHookStruct {
    vk_code: u32,
    _scan_code: u32,
    _flags: u32,
    _time: u32,
    _dw_extra_info: usize,
}

// Windows Virtual Key codes for Media Keys
pub const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
pub const VK_MEDIA_STOP: u32 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;
pub const VK_VOLUME_MUTE: u32 = 0xAD;
pub const VK_VOLUME_DOWN: u32 = 0xAE;
pub const VK_VOLUME_UP: u32 = 0xAF;

static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static HOOK_INITIALIZED: AtomicBool = AtomicBool::new(false);

// Global controls configuration virtual keys
static GLOBAL_CONTROLS_ENABLED: AtomicBool = AtomicBool::new(true);
static VK_PLAY_PAUSE: AtomicU32 = AtomicU32::new(VK_MEDIA_PLAY_PAUSE);
static VK_NEXT: AtomicU32 = AtomicU32::new(VK_MEDIA_NEXT_TRACK);
static VK_PREV: AtomicU32 = AtomicU32::new(VK_MEDIA_PREV_TRACK);
static VK_VOL_UP: AtomicU32 = AtomicU32::new(VK_VOLUME_UP);
static VK_VOL_DOWN: AtomicU32 = AtomicU32::new(VK_VOLUME_DOWN);
static VK_MUTE: AtomicU32 = AtomicU32::new(VK_VOLUME_MUTE);

pub type PlaybackActionCallback = Arc<dyn Fn(&str) + Send + Sync>;

static PLAYBACK_ACTION_CALLBACK: std::sync::OnceLock<PlaybackActionCallback> =
    std::sync::OnceLock::new();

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

/// Updates configured global playback control shortcuts.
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

/// Resolves the playback action name for a virtual key press, if enabled and matched.
pub fn match_playback_action(vk: u32) -> Option<&'static str> {
    if !GLOBAL_CONTROLS_ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    if vk == VK_PLAY_PAUSE.load(Ordering::Relaxed) || vk == VK_MEDIA_PLAY_PAUSE {
        Some("toggle_play_pause")
    } else if vk == VK_NEXT.load(Ordering::Relaxed) || vk == VK_MEDIA_NEXT_TRACK {
        Some("next_track")
    } else if vk == VK_PREV.load(Ordering::Relaxed) || vk == VK_MEDIA_PREV_TRACK {
        Some("prev_track")
    } else if vk == VK_VOL_UP.load(Ordering::Relaxed) || vk == VK_VOLUME_UP {
        Some("volume_up")
    } else if vk == VK_VOL_DOWN.load(Ordering::Relaxed) || vk == VK_VOLUME_DOWN {
        Some("volume_down")
    } else if vk == VK_MUTE.load(Ordering::Relaxed) || vk == VK_VOLUME_MUTE {
        Some("toggle_mute")
    } else {
        None
    }
}

/// Initializer for global playback shortcut listener (idempotent; avoids duplicate hooks).
pub fn init_global_shortcut_listener(
    global_controls: &crate::domain::GlobalControlsSettings,
) -> Option<JoinHandle<()>> {
    update_global_controls(global_controls);
    if HOOK_INITIALIZED.swap(true, Ordering::SeqCst) {
        return None;
    }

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
    HOOK_INITIALIZED.store(false, Ordering::SeqCst);
}

#[cfg(windows)]
unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code >= 0 {
        let kbd = *(l_param as *const KbdLlHookStruct);
        let is_down = (w_param as u32) == WM_KEYDOWN || (w_param as u32) == WM_SYSKEYDOWN;

        if is_down {
            if let Some(act) = match_playback_action(kbd.vk_code) {
                if let Some(cb) = PLAYBACK_ACTION_CALLBACK.get() {
                    cb(act);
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

        let hook: HHOOK = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(low_level_keyboard_proc),
            std::ptr::null_mut() as HINSTANCE,
            0,
        );

        if hook.is_null() {
            HOOK_INITIALIZED.store(false, Ordering::SeqCst);
            tracing::warn!(
                "Failed to install low-level keyboard hook for global playback controls"
            );
            return;
        }

        tracing::info!("Low-level keyboard hook installed for global playback controls");

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(hook);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
        HOOK_INITIALIZED.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::GlobalControlsSettings;

    #[test]
    fn playback_media_keys_and_custom_shortcuts_match_correctly() {
        let cfg = GlobalControlsSettings {
            enabled: true,
            play_pause: "F8".to_string(),
            next_track: "MediaNextTrack".to_string(),
            prev_track: "MediaPrevTrack".to_string(),
            volume_up: "VolumeUp".to_string(),
            volume_down: "VolumeDown".to_string(),
            mute: "VolumeMute".to_string(),
        };
        update_global_controls(&cfg);

        assert_eq!(match_playback_action(0x77), Some("toggle_play_pause")); // F8
        assert_eq!(
            match_playback_action(VK_MEDIA_PLAY_PAUSE),
            Some("toggle_play_pause")
        );
        assert_eq!(
            match_playback_action(VK_MEDIA_NEXT_TRACK),
            Some("next_track")
        );
        assert_eq!(
            match_playback_action(VK_MEDIA_PREV_TRACK),
            Some("prev_track")
        );
        assert_eq!(match_playback_action(VK_VOLUME_UP), Some("volume_up"));
        assert_eq!(match_playback_action(VK_VOLUME_DOWN), Some("volume_down"));
        assert_eq!(match_playback_action(VK_VOLUME_MUTE), Some("toggle_mute"));

        update_global_controls(&GlobalControlsSettings {
            enabled: false,
            ..cfg
        });
        assert_eq!(match_playback_action(VK_MEDIA_PLAY_PAUSE), None);
    }

    #[test]
    fn parse_shortcut_to_vk_and_cleanup_work_reliably() {
        assert_eq!(parse_shortcut_to_vk("F8"), Some(0x77));
        assert_eq!(parse_shortcut_to_vk("Space"), Some(0x20));
        assert_eq!(parse_shortcut_to_vk("Delete"), Some(0x2E));
        assert_eq!(parse_shortcut_to_vk("Numpad1"), Some(0x61));
        assert_ne!(
            parse_shortcut_to_vk("LeftShift"),
            parse_shortcut_to_vk("RightShift")
        );
        assert_ne!(
            parse_shortcut_to_vk("LeftCtrl"),
            parse_shortcut_to_vk("RightCtrl")
        );
        stop_global_shortcut_listener();
        assert!(!HOOK_INITIALIZED.load(Ordering::SeqCst));
    }
}
