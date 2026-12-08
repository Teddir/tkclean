#ifndef TK_MACOS_CLEAN_H
#define TK_MACOS_CLEAN_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    bool lock_keyboard;
    bool lock_trackpad_mouse;
    bool lock_touch_display;
    bool hide_cursor_when_locked;
    bool allow_emergency_shortcut;
} TKLockConfig;

typedef struct {
    bool tap_active;
    bool button_held;
    uint64_t blocked_keys;
    uint64_t blocked_pointer;
    uint64_t blocked_touches;
} TKRuntimeStats;

// Accessibility & System Settings
bool tk_is_accessibility_trusted(bool prompt);
void tk_open_accessibility_settings(void);

// Event Tap lifecycle
bool tk_start_event_tap(TKLockConfig config);
void tk_update_event_tap_config(TKLockConfig config);
void tk_stop_event_tap(void);
void tk_get_stats(TKRuntimeStats *out_stats);
void tk_reset_stats(void);

// Hardware button polling fallback (reads HID state directly)
bool tk_is_any_mouse_button_down(void);
bool tk_consume_emergency_unlock(void);

// Display sleep prevention (IOPMAssertion)
bool tk_set_prevent_display_sleep(bool prevent);

// Multi-screen dark shields & HUD layering
void tk_show_shields(double opacity, bool hide_cursor, void *hud_ns_window, void *main_ns_window);
void tk_update_shield_opacity(double opacity);
void tk_hide_shields(void *hud_ns_window, void *main_ns_window);

// Window helpers
void tk_order_hud_front(void *hud_ns_window, void *main_ns_window);
void tk_activate_app(void);

#ifdef __cplusplus
}
#endif

#endif // TK_MACOS_CLEAN_H
