mod macos;

use macos::TKLockConfig;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

const MIN_OPACITY: f64 = 0.50;
const MAX_OPACITY: f64 = 1.00;
const MIN_HOLD_MS: u64 = 1000;
const MAX_HOLD_MS: u64 = 8000;
const MAX_AUTO_UNLOCK_SECS: u64 = 3600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CleanSettings {
    pub lock_keyboard: bool,
    pub lock_trackpad_mouse: bool,
    pub lock_touch_display: bool,
    pub darken_screens: bool,
    pub screen_opacity: f64,
    pub prevent_display_sleep: bool,
    pub auto_unlock_seconds: u64,
    pub hold_to_unlock_ms: u64,
    #[serde(default = "default_true")]
    pub allow_emergency_shortcut: bool,
    #[serde(default = "default_true")]
    pub allow_quick_unlock_button: bool,
}

fn default_true() -> bool {
    true
}

impl Default for CleanSettings {
    fn default() -> Self {
        Self {
            lock_keyboard: true,
            lock_trackpad_mouse: false,
            lock_touch_display: true,
            darken_screens: true,
            screen_opacity: 0.94,
            prevent_display_sleep: true,
            auto_unlock_seconds: 60,
            hold_to_unlock_ms: 1500,
            allow_emergency_shortcut: true,
            allow_quick_unlock_button: true,
        }
    }
}

impl CleanSettings {
    pub fn sanitized(mut self) -> Self {
        self.screen_opacity = self.screen_opacity.clamp(MIN_OPACITY, MAX_OPACITY);
        self.hold_to_unlock_ms = self.hold_to_unlock_ms.clamp(MIN_HOLD_MS, MAX_HOLD_MS);
        self.auto_unlock_seconds = self.auto_unlock_seconds.min(MAX_AUTO_UNLOCK_SECS);
        // Ensure at least one input lock is active when starting, defaulting to keyboard
        if !self.lock_keyboard && !self.lock_trackpad_mouse && !self.lock_touch_display {
            self.lock_keyboard = true;
        }
        self
    }

    fn to_native(&self) -> TKLockConfig {
        TKLockConfig {
            lock_keyboard: self.lock_keyboard,
            lock_trackpad_mouse: self.lock_trackpad_mouse,
            lock_touch_display: self.lock_touch_display,
            hide_cursor_when_locked: self.lock_trackpad_mouse,
            allow_emergency_shortcut: self.allow_emergency_shortcut,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanStatusPayload {
    pub is_locked: bool,
    pub accessibility_trusted: bool,
    pub elapsed_ms: u64,
    pub remaining_auto_unlock_ms: Option<u64>,
    pub hold_progress: f64,
    pub hold_remaining_ms: u64,
    pub is_holding_unlock: bool,
    pub display_sleep_prevented: bool,
    pub blocked_keys: u64,
    pub blocked_pointer: u64,
    pub blocked_touches: u64,
    pub last_session_duration_ms: Option<u64>,
    pub unlock_reason: Option<String>,
    pub settings: CleanSettings,
}

#[derive(Debug)]
struct CleanSession {
    is_locked: bool,
    locked_at: Option<Instant>,
    hold_started_at: Option<Instant>,
    ui_holding: bool,
    display_sleep_prevented: bool,
    last_session_duration_ms: Option<u64>,
    unlock_reason: Option<String>,
    settings: CleanSettings,
}

impl Default for CleanSession {
    fn default() -> Self {
        Self {
            is_locked: false,
            locked_at: None,
            hold_started_at: None,
            ui_holding: false,
            display_sleep_prevented: false,
            last_session_duration_ms: None,
            unlock_reason: None,
            settings: CleanSettings::default(),
        }
    }
}

pub struct AppCleanState {
    session: Arc<Mutex<CleanSession>>,
    generation: Arc<AtomicU64>,
}

impl Default for AppCleanState {
    fn default() -> Self {
        Self {
            session: Arc::new(Mutex::new(CleanSession::default())),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }
}

fn compute_hold_metrics(
    hold_started_at: Option<Instant>,
    hold_target_ms: u64,
    now: Instant,
) -> (bool, f64, u64) {
    match hold_started_at {
        Some(started) => {
            let held_ms = now.saturating_duration_since(started).as_millis() as u64;
            let target = hold_target_ms.max(MIN_HOLD_MS);
            let progress = (held_ms as f64 / target as f64).clamp(0.0, 1.0);
            let remaining = target.saturating_sub(held_ms);
            (true, progress, remaining)
        }
        None => (false, 0.0, hold_target_ms),
    }
}

fn compute_remaining_auto_unlock_ms(elapsed_ms: u64, auto_unlock_seconds: u64) -> Option<u64> {
    if auto_unlock_seconds == 0 {
        return None;
    }
    let total_ms = auto_unlock_seconds.saturating_mul(1000);
    Some(total_ms.saturating_sub(elapsed_ms))
}

fn build_status(session: &CleanSession, now: Instant) -> CleanStatusPayload {
    let stats = macos::get_stats();
    let elapsed_ms = session
        .locked_at
        .map(|t| now.saturating_duration_since(t).as_millis() as u64)
        .unwrap_or(0);
    let remaining_auto_unlock_ms = if session.is_locked {
        compute_remaining_auto_unlock_ms(elapsed_ms, session.settings.auto_unlock_seconds)
    } else {
        None
    };
    let (is_holding_unlock, hold_progress, hold_remaining_ms) = if session.is_locked {
        compute_hold_metrics(session.hold_started_at, session.settings.hold_to_unlock_ms, now)
    } else {
        (false, 0.0, session.settings.hold_to_unlock_ms)
    };

    CleanStatusPayload {
        is_locked: session.is_locked,
        accessibility_trusted: macos::is_accessibility_trusted(false),
        elapsed_ms,
        remaining_auto_unlock_ms,
        hold_progress,
        hold_remaining_ms,
        is_holding_unlock,
        display_sleep_prevented: session.display_sleep_prevented,
        blocked_keys: stats.blocked_keys,
        blocked_pointer: stats.blocked_pointer,
        blocked_touches: stats.blocked_touches,
        last_session_duration_ms: session.last_session_duration_ms,
        unlock_reason: session.unlock_reason.clone(),
        settings: session.settings.clone(),
    }
}

fn get_ns_window_ptr(app: &AppHandle, label: &str) -> *mut c_void {
    app.get_webview_window(label)
        .and_then(|w| w.ns_window().ok())
        .unwrap_or(null_mut())
}

fn perform_unlock(app: &AppHandle, session_arc: &Arc<Mutex<CleanSession>>, reason: &str) {
    let now = Instant::now();
    let payload = {
        let mut session = session_arc.lock().expect("clean session mutex poisoned");
        if !session.is_locked {
            return;
        }
        let duration_ms = session
            .locked_at
            .map(|t| now.saturating_duration_since(t).as_millis() as u64)
            .unwrap_or(0);

        macos::stop_event_tap();
        macos::set_prevent_display_sleep(false);

        session.is_locked = false;
        session.locked_at = None;
        session.hold_started_at = None;
        session.ui_holding = false;
        session.display_sleep_prevented = false;
        session.last_session_duration_ms = Some(duration_ms);
        session.unlock_reason = Some(reason.to_string());

        build_status(&session, now)
    };

    let hud_ptr = get_ns_window_ptr(app, "hud");
    let main_ptr = get_ns_window_ptr(app, "main");
    macos::hide_shields(hud_ptr, main_ptr);

    if let Some(hud) = app.get_webview_window("hud") {
        let _ = hud.hide();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }

    let _ = app.emit("clean-status", payload);
}

#[tauri::command]
fn get_status(state: State<'_, AppCleanState>) -> CleanStatusPayload {
    let session = state.session.lock().expect("clean session mutex poisoned");
    build_status(&session, Instant::now())
}

#[tauri::command]
fn check_accessibility(prompt: bool) -> bool {
    macos::is_accessibility_trusted(prompt)
}

#[tauri::command]
fn open_accessibility_settings() {
    let _ = macos::is_accessibility_trusted(true);
    macos::open_accessibility_settings();
}

#[tauri::command]
fn update_cleaning_settings(
    state: State<'_, AppCleanState>,
    settings: CleanSettings,
) -> CleanStatusPayload {
    let sanitized = settings.sanitized();
    let mut session = state.session.lock().expect("clean session mutex poisoned");
    session.settings = sanitized.clone();
    if session.is_locked {
        macos::update_event_tap_config(sanitized.to_native());
        if sanitized.darken_screens {
            macos::update_shield_opacity(sanitized.screen_opacity);
        }
    }
    build_status(&session, Instant::now())
}

#[tauri::command]
fn set_ui_hold(
    app: AppHandle,
    state: State<'_, AppCleanState>,
    holding: bool,
) -> CleanStatusPayload {
    let should_unlock;
    let payload = {
        let mut session = state.session.lock().expect("clean session mutex poisoned");
        let now = Instant::now();
        session.ui_holding = holding && session.is_locked;
        if session.is_locked {
            if holding {
                if session.hold_started_at.is_none() {
                    session.hold_started_at = Some(now);
                }
            } else if !macos::is_any_mouse_button_down() {
                session.hold_started_at = None;
            }
        }
        let p = build_status(&session, now);
        should_unlock = session.is_locked && p.hold_progress >= 1.0;
        p
    };

    if should_unlock {
        state.generation.fetch_add(1, Ordering::SeqCst);
        perform_unlock(&app, &state.session, "Hold completed");
        let session = state.session.lock().expect("clean session mutex poisoned");
        return build_status(&session, Instant::now());
    }
    payload
}

#[tauri::command]
fn quick_unlock(app: AppHandle, state: State<'_, AppCleanState>) -> Result<CleanStatusPayload, String> {
    {
        let session = state.session.lock().expect("clean session mutex poisoned");
        if !session.is_locked {
            return Ok(build_status(&session, Instant::now()));
        }
        if session.settings.lock_trackpad_mouse || !session.settings.allow_quick_unlock_button {
            return Err("Quick unlock button is disabled while Trackpad & Mouse lock is active.".to_string());
        }
    }
    state.generation.fetch_add(1, Ordering::SeqCst);
    perform_unlock(&app, &state.session, "Quick unlock button");
    let session = state.session.lock().expect("clean session mutex poisoned");
    Ok(build_status(&session, Instant::now()))
}

#[tauri::command]
fn start_cleaning(
    app: AppHandle,
    state: State<'_, AppCleanState>,
    settings: CleanSettings,
) -> Result<CleanStatusPayload, String> {
    if !macos::is_accessibility_trusted(true) {
        return Err(
            "Accessibility permission is required to lock your keyboard, trackpad, and touch display."
                .to_string(),
        );
    }

    let sanitized = settings.sanitized();

    {
        let session = state.session.lock().expect("clean session mutex poisoned");
        if session.is_locked {
            return Ok(build_status(&session, Instant::now()));
        }
    }

    macos::reset_stats();
    if !macos::start_event_tap(sanitized.to_native()) {
        return Err(
            "Could not install macOS input event tap. Verify Accessibility permission in System Settings."
                .to_string(),
        );
    }

    let sleep_prevented = if sanitized.prevent_display_sleep {
        macos::set_prevent_display_sleep(true)
    } else {
        macos::set_prevent_display_sleep(false);
        false
    };

    let now = Instant::now();
    let payload = {
        let mut session = state.session.lock().expect("clean session mutex poisoned");
        session.is_locked = true;
        session.locked_at = Some(now);
        session.hold_started_at = None;
        session.ui_holding = false;
        session.display_sleep_prevented = sleep_prevented;
        session.unlock_reason = None;
        session.settings = sanitized.clone();
        build_status(&session, now)
    };

    if let Some(hud) = app.get_webview_window("hud") {
        let _ = hud.center();
        let _ = hud.show();
    }

    let hud_ptr = get_ns_window_ptr(&app, "hud");
    let main_ptr = get_ns_window_ptr(&app, "main");
    if sanitized.darken_screens {
        macos::show_shields(
            sanitized.screen_opacity,
            sanitized.lock_trackpad_mouse,
            hud_ptr,
            main_ptr,
        );
    } else {
        macos::order_hud_front(hud_ptr, main_ptr);
    }

    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }

    let _ = app.emit("clean-status", payload.clone());

    // Spawn high-frequency monitor loop (33ms) for hold-to-unlock, elapsed time, and auto-unlock timer
    let gen_id = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let gen_arc = Arc::clone(&state.generation);
    let session_arc = Arc::clone(&state.session);
    let app_handle = app.clone();

    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(33));

            if gen_arc.load(Ordering::SeqCst) != gen_id {
                break;
            }

            let now = Instant::now();
            enum LoopAction {
                Continue(CleanStatusPayload),
                Unlock(&'static str),
                Stop,
            }

            let action = {
                let mut session = session_arc.lock().expect("clean session mutex poisoned");
                if !session.is_locked {
                    LoopAction::Stop
                } else if macos::consume_emergency_unlock() {
                    LoopAction::Unlock("Emergency shortcut (⌃⌥⌘U)")
                } else {
                    let button_down = session.ui_holding || macos::is_any_mouse_button_down();
                    if button_down {
                        if session.hold_started_at.is_none() {
                            session.hold_started_at = Some(now);
                        }
                    } else {
                        session.hold_started_at = None;
                    }

                    let status = build_status(&session, now);
                    if status.hold_progress >= 1.0 {
                        LoopAction::Unlock("Hold completed")
                    } else if matches!(status.remaining_auto_unlock_ms, Some(0)) {
                        LoopAction::Unlock("Auto-unlock timer completed")
                    } else {
                        LoopAction::Continue(status)
                    }
                }
            };

            match action {
                LoopAction::Stop => break,
                LoopAction::Unlock(reason) => {
                    perform_unlock(&app_handle, &session_arc, reason);
                    break;
                }
                LoopAction::Continue(status) => {
                    let _ = app_handle.emit("clean-status", status);
                }
            }
        }
    });

    Ok(payload)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = AppCleanState::default();
    let cleanup_session = Arc::clone(&state.session);
    let cleanup_gen = Arc::clone(&state.generation);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_status,
            check_accessibility,
            open_accessibility_settings,
            start_cleaning,
            update_cleaning_settings,
            set_ui_hold,
            quick_unlock,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if label == "hud" {
                    // Prevent accidental closing of the HUD while cleaning
                    api.prevent_close();
                } else if label == "main" {
                    let state = window.state::<AppCleanState>();
                    let is_locked = state
                        .session
                        .lock()
                        .map(|s| s.is_locked)
                        .unwrap_or(false);
                    if is_locked {
                        api.prevent_close();
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |_app_handle, event| {
        if let RunEvent::Exit = event {
            cleanup_gen.fetch_add(1, Ordering::SeqCst);
            macos::stop_event_tap();
            macos::set_prevent_display_sleep(false);
            if let Ok(mut session) = cleanup_session.lock() {
                session.is_locked = false;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sanitization_clamps_bounds_and_keeps_one_lock() {
        let dirty = CleanSettings {
            lock_keyboard: false,
            lock_trackpad_mouse: false,
            lock_touch_display: false,
            darken_screens: true,
            screen_opacity: 0.1,
            prevent_display_sleep: true,
            auto_unlock_seconds: 99999,
            hold_to_unlock_ms: 100,
            allow_emergency_shortcut: true,
            allow_quick_unlock_button: true,
        };
        let clean = dirty.sanitized();
        assert!(clean.lock_keyboard);
        assert!((clean.screen_opacity - MIN_OPACITY).abs() < f64::EPSILON);
        assert_eq!(clean.hold_to_unlock_ms, MIN_HOLD_MS);
        assert_eq!(clean.auto_unlock_seconds, MAX_AUTO_UNLOCK_SECS);
    }

    #[test]
    fn default_settings_include_anti_lockout_safeguards() {
        let defaults = CleanSettings::default();
        assert!(!defaults.lock_trackpad_mouse);
        assert_eq!(defaults.auto_unlock_seconds, 60);
        assert!(defaults.allow_emergency_shortcut);
        assert!(defaults.allow_quick_unlock_button);
    }

    #[test]
    fn hold_metrics_compute_progress_and_remaining() {
        let start = Instant::now();
        let half = start + Duration::from_millis(1250);
        let (holding, progress, remaining) = compute_hold_metrics(Some(start), 2500, half);
        assert!(holding);
        assert!((progress - 0.5).abs() < 0.01);
        assert_eq!(remaining, 1250);

        let done = start + Duration::from_millis(3000);
        let (_, progress_done, remaining_done) = compute_hold_metrics(Some(start), 2500, done);
        assert!((progress_done - 1.0).abs() < f64::EPSILON);
        assert_eq!(remaining_done, 0);
    }

    #[test]
    fn auto_unlock_remaining_calculates_correctly() {
        assert_eq!(compute_remaining_auto_unlock_ms(5000, 0), None);
        assert_eq!(compute_remaining_auto_unlock_ms(15000, 60), Some(45000));
        assert_eq!(compute_remaining_auto_unlock_ms(70000, 60), Some(0));
    }
}
