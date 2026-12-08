use std::ffi::c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TKLockConfig {
    pub lock_keyboard: bool,
    pub lock_trackpad_mouse: bool,
    pub lock_touch_display: bool,
    pub hide_cursor_when_locked: bool,
    pub allow_emergency_shortcut: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TKRuntimeStats {
    pub tap_active: bool,
    pub button_held: bool,
    pub blocked_keys: u64,
    pub blocked_pointer: u64,
    pub blocked_touches: u64,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn tk_is_accessibility_trusted(prompt: bool) -> bool;
    fn tk_open_accessibility_settings();
    fn tk_start_event_tap(config: TKLockConfig) -> bool;
    fn tk_update_event_tap_config(config: TKLockConfig);
    fn tk_stop_event_tap();
    fn tk_get_stats(out_stats: *mut TKRuntimeStats);
    fn tk_reset_stats();
    fn tk_is_any_mouse_button_down() -> bool;
    fn tk_consume_emergency_unlock() -> bool;
    fn tk_set_prevent_display_sleep(prevent: bool) -> bool;
    fn tk_show_shields(
        opacity: f64,
        hide_cursor: bool,
        hud_ns_window: *mut c_void,
        main_ns_window: *mut c_void,
    );
    fn tk_update_shield_opacity(opacity: f64);
    fn tk_hide_shields(hud_ns_window: *mut c_void, main_ns_window: *mut c_void);
    fn tk_order_hud_front(hud_ns_window: *mut c_void, main_ns_window: *mut c_void);
}

#[cfg(target_os = "macos")]
pub fn is_accessibility_trusted(prompt: bool) -> bool {
    unsafe { tk_is_accessibility_trusted(prompt) }
}

#[cfg(not(target_os = "macos"))]
pub fn is_accessibility_trusted(_prompt: bool) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn open_accessibility_settings() {
    unsafe { tk_open_accessibility_settings() }
}

#[cfg(not(target_os = "macos"))]
pub fn open_accessibility_settings() {}

#[cfg(target_os = "macos")]
pub fn start_event_tap(config: TKLockConfig) -> bool {
    unsafe { tk_start_event_tap(config) }
}

#[cfg(not(target_os = "macos"))]
pub fn start_event_tap(_config: TKLockConfig) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn update_event_tap_config(config: TKLockConfig) {
    unsafe { tk_update_event_tap_config(config) }
}

#[cfg(not(target_os = "macos"))]
pub fn update_event_tap_config(_config: TKLockConfig) {}

#[cfg(target_os = "macos")]
pub fn stop_event_tap() {
    unsafe { tk_stop_event_tap() }
}

#[cfg(not(target_os = "macos"))]
pub fn stop_event_tap() {}

#[cfg(target_os = "macos")]
pub fn get_stats() -> TKRuntimeStats {
    let mut stats = TKRuntimeStats::default();
    unsafe { tk_get_stats(&mut stats as *mut TKRuntimeStats) };
    stats
}

#[cfg(not(target_os = "macos"))]
pub fn get_stats() -> TKRuntimeStats {
    TKRuntimeStats::default()
}

#[cfg(target_os = "macos")]
pub fn reset_stats() {
    unsafe { tk_reset_stats() }
}

#[cfg(not(target_os = "macos"))]
pub fn reset_stats() {}

#[cfg(target_os = "macos")]
pub fn is_any_mouse_button_down() -> bool {
    unsafe { tk_is_any_mouse_button_down() }
}

#[cfg(not(target_os = "macos"))]
pub fn is_any_mouse_button_down() -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn consume_emergency_unlock() -> bool {
    unsafe { tk_consume_emergency_unlock() }
}

#[cfg(not(target_os = "macos"))]
pub fn consume_emergency_unlock() -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn set_prevent_display_sleep(prevent: bool) -> bool {
    unsafe { tk_set_prevent_display_sleep(prevent) }
}

#[cfg(not(target_os = "macos"))]
pub fn set_prevent_display_sleep(_prevent: bool) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn show_shields(
    opacity: f64,
    hide_cursor: bool,
    hud_ns_window: *mut c_void,
    main_ns_window: *mut c_void,
) {
    unsafe { tk_show_shields(opacity, hide_cursor, hud_ns_window, main_ns_window) }
}

#[cfg(not(target_os = "macos"))]
pub fn show_shields(
    _opacity: f64,
    _hide_cursor: bool,
    _hud_ns_window: *mut c_void,
    _main_ns_window: *mut c_void,
) {
}

#[cfg(target_os = "macos")]
pub fn update_shield_opacity(opacity: f64) {
    unsafe { tk_update_shield_opacity(opacity) }
}

#[cfg(not(target_os = "macos"))]
pub fn update_shield_opacity(_opacity: f64) {}

#[cfg(target_os = "macos")]
pub fn hide_shields(hud_ns_window: *mut c_void, main_ns_window: *mut c_void) {
    unsafe { tk_hide_shields(hud_ns_window, main_ns_window) }
}

#[cfg(not(target_os = "macos"))]
pub fn hide_shields(_hud_ns_window: *mut c_void, _main_ns_window: *mut c_void) {}

#[cfg(target_os = "macos")]
pub fn order_hud_front(hud_ns_window: *mut c_void, main_ns_window: *mut c_void) {
    unsafe { tk_order_hud_front(hud_ns_window, main_ns_window) }
}

#[cfg(not(target_os = "macos"))]
pub fn order_hud_front(_hud_ns_window: *mut c_void, _main_ns_window: *mut c_void) {}
