#import "macos_clean.h"

#import <Cocoa/Cocoa.h>
#import <ApplicationServices/ApplicationServices.h>
#import <IOKit/pwr_mgt/IOPMLib.h>
#import <pthread.h>
#import <stdatomic.h>

#ifndef TK_EVENT_SYSTEM_DEFINED
#define TK_EVENT_SYSTEM_DEFINED ((CGEventType)14)
#endif

#ifndef TK_EVENT_DIRECT_TOUCH
#define TK_EVENT_DIRECT_TOUCH ((CGEventType)37)
#endif

#ifndef TK_SUBTYPE_MOUSE_TOUCH
#define TK_SUBTYPE_MOUSE_TOUCH 3
#endif

#ifndef TK_KEYCODE_ANSI_U
#define TK_KEYCODE_ANSI_U 0x20
#endif

// ---------------------------------------------------------------------------
// Global Atomic State for Event Tap
// ---------------------------------------------------------------------------

static CFMachPortRef g_event_tap = NULL;
static CFRunLoopSourceRef g_run_loop_source = NULL;
static CFRunLoopRef g_tap_run_loop = NULL;
static pthread_t g_tap_thread;
static bool g_tap_thread_running = false;
static pthread_mutex_t g_tap_mutex = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t g_tap_cond = PTHREAD_COND_INITIALIZER;
static bool g_tap_init_done = false;
static bool g_tap_init_ok = false;

static _Atomic bool g_lock_keyboard = false;
static _Atomic bool g_lock_trackpad_mouse = false;
static _Atomic bool g_lock_touch_display = false;
static _Atomic bool g_hide_cursor = false;
static _Atomic bool g_allow_emergency_shortcut = true;
static _Atomic bool g_emergency_unlock_requested = false;
static _Atomic bool g_button_held = false;
static _Atomic bool g_left_down = false;
static _Atomic bool g_right_down = false;
static _Atomic bool g_other_down = false;

static _Atomic uint64_t g_blocked_keys = 0;
static _Atomic uint64_t g_blocked_pointer = 0;
static _Atomic uint64_t g_blocked_touches = 0;

static IOPMAssertionID g_sleep_assertion = 0;
static bool g_sleep_assertion_active = false;

// ---------------------------------------------------------------------------
// Invisible Cursor & Custom Shield View / Window
// ---------------------------------------------------------------------------

static NSCursor *tk_invisible_cursor(void) {
    static NSCursor *cursor = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        NSImage *img = [[NSImage alloc] initWithSize:NSMakeSize(1, 1)];
        [img lockFocus];
        [[NSColor clearColor] set];
        NSRectFill(NSMakeRect(0, 0, 1, 1));
        [img unlockFocus];
        cursor = [[NSCursor alloc] initWithImage:img hotSpot:NSZeroPoint];
    });
    return cursor;
}

@interface TKShieldView : NSView
@property (nonatomic, assign) BOOL hideCursor;
@end

@implementation TKShieldView

- (BOOL)acceptsFirstResponder {
    return YES;
}

- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    return YES;
}

- (NSTouchTypeMask)allowedTouchTypes {
    // Reject all direct and indirect touches at the AppKit view layer too
    return 0;
}

- (BOOL)wantsRestingTouches {
    return NO;
}

- (NSTouchBar *)makeTouchBar {
    // Empty Touch Bar disables default Touch Bar strip buttons while TKClean is active
    NSTouchBar *bar = [[NSTouchBar alloc] init];
    bar.defaultItemIdentifiers = @[];
    return bar;
}

- (void)resetCursorRects {
    [super resetCursorRects];
    if (self.hideCursor) {
        [self addCursorRect:self.bounds cursor:tk_invisible_cursor()];
    }
}

// Absorb all keyboard/mouse/touch events silently without system beep
- (void)keyDown:(NSEvent *)event { (void)event; }
- (void)keyUp:(NSEvent *)event { (void)event; }
- (void)flagsChanged:(NSEvent *)event { (void)event; }
- (void)mouseDown:(NSEvent *)event { (void)event; }
- (void)mouseUp:(NSEvent *)event { (void)event; }
- (void)mouseMoved:(NSEvent *)event { (void)event; }
- (void)mouseDragged:(NSEvent *)event { (void)event; }
- (void)rightMouseDown:(NSEvent *)event { (void)event; }
- (void)rightMouseUp:(NSEvent *)event { (void)event; }
- (void)otherMouseDown:(NSEvent *)event { (void)event; }
- (void)otherMouseUp:(NSEvent *)event { (void)event; }
- (void)scrollWheel:(NSEvent *)event { (void)event; }
- (void)touchesBeganWithEvent:(NSEvent *)event { (void)event; }
- (void)touchesMovedWithEvent:(NSEvent *)event { (void)event; }
- (void)touchesEndedWithEvent:(NSEvent *)event { (void)event; }
- (void)touchesCancelledWithEvent:(NSEvent *)event { (void)event; }
- (void)magnifyWithEvent:(NSEvent *)event { (void)event; }
- (void)swipeWithEvent:(NSEvent *)event { (void)event; }
- (void)rotateWithEvent:(NSEvent *)event { (void)event; }

@end

@interface TKShieldWindow : NSWindow
@end

@implementation TKShieldWindow

- (BOOL)canBecomeKeyWindow {
    return YES;
}

- (BOOL)canBecomeMainWindow {
    return NO;
}

- (NSTouchBar *)makeTouchBar {
    NSTouchBar *bar = [[NSTouchBar alloc] init];
    bar.defaultItemIdentifiers = @[];
    return bar;
}

@end

static NSMutableArray<TKShieldWindow *> *g_shield_windows = nil;

// ---------------------------------------------------------------------------
// Accessibility Helpers
// ---------------------------------------------------------------------------

bool tk_is_accessibility_trusted(bool prompt) {
    NSDictionary *options = @{
        (__bridge NSString *)kAXTrustedCheckOptionPrompt: @(prompt)
    };
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
}

void tk_open_accessibility_settings(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
        if (url != nil) {
            [[NSWorkspace sharedWorkspace] openURL:url];
        }
    });
}

// ---------------------------------------------------------------------------
// CGEventTap Callback & Thread
// ---------------------------------------------------------------------------

static void tk_update_button_held_flag(void) {
    bool held = atomic_load(&g_left_down) || atomic_load(&g_right_down) || atomic_load(&g_other_down);
    atomic_store(&g_button_held, held);
}

static bool tk_is_touch_event(CGEventType type, CGEventRef event) {
    (void)event;
    uint32_t raw_type = (uint32_t)type;

    // Only intercept genuine direct touchscreen / digitizer events.
    // NOTE: MacBook trackpads emit kCGMouseEventSubtype == 3 (NX_SUBTYPE_MOUSE_TOUCH)
    // and trackpad gesture events; those must NOT be treated as touch-display events
    // so trackpad movement and hold-to-unlock never freeze when Trackpad Lock is OFF.
    return raw_type == TK_EVENT_DIRECT_TOUCH ||
           raw_type == (uint32_t)kCGEventTabletPointer ||
           raw_type == (uint32_t)kCGEventTabletProximity;
}

static CGEventRef tk_event_tap_callback(
    CGEventTapProxy proxy,
    CGEventType type,
    CGEventRef event,
    void *refcon
) {
    (void)proxy;
    (void)refcon;

    // Re-enable immediately if macOS disables the tap due to timeout or user input
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        if (g_event_tap != NULL) {
            CGEventTapEnable(g_event_tap, true);
        }
        return event;
    }

    bool lock_kbd = atomic_load(&g_lock_keyboard);
    bool lock_ptr = atomic_load(&g_lock_trackpad_mouse);
    bool lock_touch = atomic_load(&g_lock_touch_display);

    // 1. Keyboard, Modifier Keys, and System/Touch Bar Keys (NX_SYSDEFINED = 14)
    if (type == kCGEventKeyDown ||
        type == kCGEventKeyUp ||
        type == kCGEventFlagsChanged ||
        type == TK_EVENT_SYSTEM_DEFINED) {
        // Optional failsafe emergency shortcut: Control + Option + Command + U
        if (type == kCGEventKeyDown && atomic_load(&g_allow_emergency_shortcut)) {
            CGEventFlags flags = CGEventGetFlags(event);
            CGEventFlags required = kCGEventFlagMaskControl | kCGEventFlagMaskAlternate | kCGEventFlagMaskCommand;
            int64_t keycode = CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
            if ((flags & required) == required && keycode == TK_KEYCODE_ANSI_U) {
                atomic_store(&g_emergency_unlock_requested, true);
                return NULL;
            }
        }
        if (lock_kbd) {
            if (type == kCGEventKeyDown || type == kCGEventFlagsChanged || type == TK_EVENT_SYSTEM_DEFINED) {
                atomic_fetch_add(&g_blocked_keys, 1);
            }
            return NULL;
        }
        return event;
    }

    // 2. Touch Display (PROLED XDR Touch Display / DirectTouch / Digitizer)
    if (tk_is_touch_event(type, event)) {
        if (lock_touch) {
            if (type == TK_EVENT_DIRECT_TOUCH || type == kCGEventTabletPointer) {
                atomic_fetch_add(&g_blocked_touches, 1);
            }
            return NULL;
        }
        return event;
    }

    // 3. Trackpad & Mouse Button Hold Detection (works even when trackpad/mouse is locked!)
    // Touch-synthesized events with lock_touch=true already returned NULL above so screen wipes cannot unlock.
    switch (type) {
        case kCGEventLeftMouseDown:
            atomic_store(&g_left_down, true);
            tk_update_button_held_flag();
            if (lock_ptr) {
                atomic_fetch_add(&g_blocked_pointer, 1);
                return NULL;
            }
            return event;

        case kCGEventLeftMouseUp:
            atomic_store(&g_left_down, false);
            tk_update_button_held_flag();
            if (lock_ptr) {
                return NULL;
            }
            return event;

        case kCGEventRightMouseDown:
            atomic_store(&g_right_down, true);
            tk_update_button_held_flag();
            if (lock_ptr) {
                atomic_fetch_add(&g_blocked_pointer, 1);
                return NULL;
            }
            return event;

        case kCGEventRightMouseUp:
            atomic_store(&g_right_down, false);
            tk_update_button_held_flag();
            if (lock_ptr) {
                return NULL;
            }
            return event;

        case kCGEventOtherMouseDown:
            atomic_store(&g_other_down, true);
            tk_update_button_held_flag();
            if (lock_ptr) {
                atomic_fetch_add(&g_blocked_pointer, 1);
                return NULL;
            }
            return event;

        case kCGEventOtherMouseUp:
            atomic_store(&g_other_down, false);
            tk_update_button_held_flag();
            if (lock_ptr) {
                return NULL;
            }
            return event;

        case kCGEventMouseMoved:
        case kCGEventLeftMouseDragged:
        case kCGEventRightMouseDragged:
        case kCGEventOtherMouseDragged:
        case kCGEventScrollWheel:
            if (lock_ptr) {
                if (type == kCGEventScrollWheel) {
                    atomic_fetch_add(&g_blocked_pointer, 1);
                }
                return NULL;
            }
            return event;

        default:
            // Also block NSEventTypePressure (34) when trackpad/mouse is locked
            if ((uint32_t)type == 34 && lock_ptr) {
                return NULL;
            }
            return event;
    }
}

static void *tk_tap_thread_main(void *arg) {
    (void)arg;
    @autoreleasepool {
        CFMachPortRef tap = CGEventTapCreate(
            kCGHIDEventTap,
            kCGHeadInsertEventTap,
            kCGEventTapOptionDefault,
            kCGEventMaskForAllEvents,
            tk_event_tap_callback,
            NULL
        );

        pthread_mutex_lock(&g_tap_mutex);
        if (tap == NULL) {
            g_tap_init_ok = false;
            g_tap_init_done = true;
            pthread_cond_signal(&g_tap_cond);
            pthread_mutex_unlock(&g_tap_mutex);
            return NULL;
        }

        CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0);
        CFRunLoopRef rl = CFRunLoopGetCurrent();
        CFRunLoopAddSource(rl, source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap, true);

        g_event_tap = tap;
        g_run_loop_source = source;
        g_tap_run_loop = rl;
        g_tap_init_ok = true;
        g_tap_init_done = true;
        pthread_cond_signal(&g_tap_cond);
        pthread_mutex_unlock(&g_tap_mutex);

        CFRunLoopRun();

        // Cleanup on exit
        pthread_mutex_lock(&g_tap_mutex);
        if (g_event_tap != NULL) {
            CGEventTapEnable(g_event_tap, false);
            CFMachPortInvalidate(g_event_tap);
            CFRelease(g_event_tap);
            g_event_tap = NULL;
        }
        if (g_run_loop_source != NULL) {
            CFRunLoopRemoveSource(rl, g_run_loop_source, kCFRunLoopCommonModes);
            CFRelease(g_run_loop_source);
            g_run_loop_source = NULL;
        }
        g_tap_run_loop = NULL;
        pthread_mutex_unlock(&g_tap_mutex);
    }
    return NULL;
}

bool tk_start_event_tap(TKLockConfig config) {
    tk_stop_event_tap();

    atomic_store(&g_lock_keyboard, config.lock_keyboard);
    atomic_store(&g_lock_trackpad_mouse, config.lock_trackpad_mouse);
    atomic_store(&g_lock_touch_display, config.lock_touch_display);
    atomic_store(&g_hide_cursor, config.hide_cursor_when_locked);
    atomic_store(&g_allow_emergency_shortcut, config.allow_emergency_shortcut);
    atomic_store(&g_emergency_unlock_requested, false);

    atomic_store(&g_left_down, false);
    atomic_store(&g_right_down, false);
    atomic_store(&g_other_down, false);
    atomic_store(&g_button_held, false);
    tk_reset_stats();

    pthread_mutex_lock(&g_tap_mutex);
    g_tap_init_done = false;
    g_tap_init_ok = false;

    int err = pthread_create(&g_tap_thread, NULL, tk_tap_thread_main, NULL);
    if (err != 0) {
        pthread_mutex_unlock(&g_tap_mutex);
        return false;
    }

    while (!g_tap_init_done) {
        pthread_cond_wait(&g_tap_cond, &g_tap_mutex);
    }
    bool ok = g_tap_init_ok;
    g_tap_thread_running = ok;
    pthread_mutex_unlock(&g_tap_mutex);

    if (!ok) {
        pthread_join(g_tap_thread, NULL);
    }
    return ok;
}

void tk_update_event_tap_config(TKLockConfig config) {
    atomic_store(&g_lock_keyboard, config.lock_keyboard);
    atomic_store(&g_lock_trackpad_mouse, config.lock_trackpad_mouse);
    atomic_store(&g_lock_touch_display, config.lock_touch_display);
    atomic_store(&g_hide_cursor, config.hide_cursor_when_locked);
    atomic_store(&g_allow_emergency_shortcut, config.allow_emergency_shortcut);
}

void tk_stop_event_tap(void) {
    pthread_mutex_lock(&g_tap_mutex);
    bool was_running = g_tap_thread_running;
    CFRunLoopRef rl = g_tap_run_loop;
    g_tap_thread_running = false;
    pthread_mutex_unlock(&g_tap_mutex);

    if (was_running) {
        if (rl != NULL) {
            CFRunLoopStop(rl);
        }
        pthread_join(g_tap_thread, NULL);
    }

    atomic_store(&g_lock_keyboard, false);
    atomic_store(&g_lock_trackpad_mouse, false);
    atomic_store(&g_lock_touch_display, false);
    atomic_store(&g_left_down, false);
    atomic_store(&g_right_down, false);
    atomic_store(&g_other_down, false);
    atomic_store(&g_button_held, false);
}

void tk_get_stats(TKRuntimeStats *out_stats) {
    if (out_stats == NULL) return;
    out_stats->tap_active = (g_event_tap != NULL);
    out_stats->button_held = atomic_load(&g_button_held);
    out_stats->blocked_keys = atomic_load(&g_blocked_keys);
    out_stats->blocked_pointer = atomic_load(&g_blocked_pointer);
    out_stats->blocked_touches = atomic_load(&g_blocked_touches);
}

void tk_reset_stats(void) {
    atomic_store(&g_blocked_keys, 0);
    atomic_store(&g_blocked_pointer, 0);
    atomic_store(&g_blocked_touches, 0);
}

bool tk_is_any_mouse_button_down(void) {
    if (atomic_load(&g_button_held)) {
        return true;
    }
    return CGEventSourceButtonState(kCGEventSourceStateHIDSystemState, kCGMouseButtonLeft) ||
           CGEventSourceButtonState(kCGEventSourceStateHIDSystemState, kCGMouseButtonRight) ||
           CGEventSourceButtonState(kCGEventSourceStateHIDSystemState, kCGMouseButtonCenter);
}

bool tk_consume_emergency_unlock(void) {
    return atomic_exchange(&g_emergency_unlock_requested, false);
}

// ---------------------------------------------------------------------------
// Display Sleep Prevention (IOPMAssertion)
// ---------------------------------------------------------------------------

bool tk_set_prevent_display_sleep(bool prevent) {
    if (prevent) {
        if (g_sleep_assertion_active) {
            return true;
        }
        IOReturn result = IOPMAssertionCreateWithName(
            kIOPMAssertionTypePreventUserIdleDisplaySleep,
            kIOPMAssertionLevelOn,
            CFSTR("TKClean keeping display awake for cleaning"),
            &g_sleep_assertion
        );
        g_sleep_assertion_active = (result == kIOReturnSuccess);
        return g_sleep_assertion_active;
    } else {
        if (g_sleep_assertion_active) {
            IOPMAssertionRelease(g_sleep_assertion);
            g_sleep_assertion = 0;
            g_sleep_assertion_active = false;
        }
        return true;
    }
}

// ---------------------------------------------------------------------------
// Multi-Screen Dark Shields & HUD Layering
// ---------------------------------------------------------------------------

static void tk_configure_hud_window_internal(NSWindow *hud, BOOL hideCursor) {
    if (hud == nil) return;
    [hud setLevel:NSScreenSaverWindowLevel];
    [hud setCollectionBehavior:
        NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary |
        NSWindowCollectionBehaviorStationary];
    if ([hud contentView] != nil) {
        [[hud contentView] setAllowedTouchTypes:0];
        [[hud contentView] setWantsRestingTouches:NO];
    }
    (void)hideCursor;
    [hud center];
    [hud makeKeyAndOrderFront:nil];
    [hud orderFrontRegardless];
}

void tk_show_shields(double opacity, bool hide_cursor, void *hud_ns_window, void *main_ns_window) {
    dispatch_async(dispatch_get_main_queue(), ^{
        @autoreleasepool {
            if (g_shield_windows == nil) {
                g_shield_windows = [[NSMutableArray alloc] init];
            }
            for (TKShieldWindow *w in g_shield_windows) {
                [w orderOut:nil];
                [w close];
            }
            [g_shield_windows removeAllObjects];

            double clamped = opacity < 0.0 ? 0.0 : (opacity > 1.0 ? 1.0 : opacity);
            NSColor *bgColor = [NSColor colorWithCalibratedRed:0.012 green:0.014 blue:0.020 alpha:clamped];

            // Disable automatic Touch Bar customization and replace active Touch Bar with blank strip
            if ([NSApp respondsToSelector:@selector(setAutomaticCustomizeTouchBarMenuItemEnabled:)]) {
                [NSApp setAutomaticCustomizeTouchBarMenuItemEnabled:NO];
            }

            // Cover every connected screen so smudges are visible across all monitors
            for (NSScreen *screen in [NSScreen screens]) {
                NSRect frame = [screen frame];
                TKShieldWindow *win = [[TKShieldWindow alloc]
                    initWithContentRect:frame
                              styleMask:NSWindowStyleMaskBorderless
                                backing:NSBackingStoreBuffered
                                  defer:NO];
                [win setReleasedWhenClosed:NO];
                [win setLevel:(NSScreenSaverWindowLevel - 1)];
                [win setOpaque:NO];
                [win setHasShadow:NO];
                [win setBackgroundColor:bgColor];
                [win setIgnoresMouseEvents:NO];
                [win setCollectionBehavior:
                    NSWindowCollectionBehaviorCanJoinAllSpaces |
                    NSWindowCollectionBehaviorFullScreenAuxiliary |
                    NSWindowCollectionBehaviorStationary |
                    NSWindowCollectionBehaviorIgnoresCycle];

                TKShieldView *view = [[TKShieldView alloc] initWithFrame:NSMakeRect(0, 0, frame.size.width, frame.size.height)];
                view.hideCursor = hide_cursor ? YES : NO;
                [win setContentView:view];
                [win invalidateCursorRectsForView:view];
                [win setFrame:frame display:YES];
                [win orderFrontRegardless];
                [g_shield_windows addObject:win];
            }

            if (main_ns_window != NULL) {
                NSWindow *mainWin = (__bridge NSWindow *)main_ns_window;
                [mainWin orderOut:nil];
            }

            if (hud_ns_window != NULL) {
                NSWindow *hud = (__bridge NSWindow *)hud_ns_window;
                tk_configure_hud_window_internal(hud, hide_cursor ? YES : NO);
            }

            // Hide Dock & Menu Bar gently while cleaning so nothing behind can be tapped
            [NSApp setPresentationOptions:
                NSApplicationPresentationAutoHideDock |
                NSApplicationPresentationAutoHideMenuBar];

            [NSApp activateIgnoringOtherApps:YES];
        }
    });
}

void tk_update_shield_opacity(double opacity) {
    dispatch_async(dispatch_get_main_queue(), ^{
        @autoreleasepool {
            double clamped = opacity < 0.0 ? 0.0 : (opacity > 1.0 ? 1.0 : opacity);
            NSColor *bgColor = [NSColor colorWithCalibratedRed:0.012 green:0.014 blue:0.020 alpha:clamped];
            for (TKShieldWindow *w in g_shield_windows) {
                [w setBackgroundColor:bgColor];
            }
        }
    });
}

void tk_hide_shields(void *hud_ns_window, void *main_ns_window) {
    dispatch_async(dispatch_get_main_queue(), ^{
        @autoreleasepool {
            [NSApp setPresentationOptions:NSApplicationPresentationDefault];

            for (TKShieldWindow *w in g_shield_windows) {
                [w orderOut:nil];
                [w close];
            }
            [g_shield_windows removeAllObjects];

            if (hud_ns_window != NULL) {
                NSWindow *hud = (__bridge NSWindow *)hud_ns_window;
                [hud orderOut:nil];
            }

            if (main_ns_window != NULL) {
                NSWindow *mainWin = (__bridge NSWindow *)main_ns_window;
                [mainWin makeKeyAndOrderFront:nil];
                [mainWin orderFrontRegardless];
            }

            [NSApp activateIgnoringOtherApps:YES];
        }
    });
}

void tk_order_hud_front(void *hud_ns_window, void *main_ns_window) {
    dispatch_async(dispatch_get_main_queue(), ^{
        @autoreleasepool {
            if (main_ns_window != NULL) {
                NSWindow *mainWin = (__bridge NSWindow *)main_ns_window;
                [mainWin orderOut:nil];
            }
            if (hud_ns_window != NULL) {
                NSWindow *hud = (__bridge NSWindow *)hud_ns_window;
                tk_configure_hud_window_internal(hud, NO);
            }
            [NSApp activateIgnoringOtherApps:YES];
        }
    });
}

void tk_activate_app(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        [NSApp activateIgnoringOtherApps:YES];
    });
}
