# Security & Privacy Policy

## Why TKClean Requests Accessibility Permission

TKClean uses macOS `CGEventTapCreate` (`kCGHIDEventTap`) in [`src-tauri/native/macos_clean.m`](src-tauri/native/macos_clean.m) to intercept and discard keyboard, modifier, Touch Bar, pointer, and touch-display events while cleaning mode is active. macOS requires **Accessibility** permission for any application that installs an active HID event tap.

## Privacy Guarantees

- **No keylogging or event storage**: Key codes and pointer/touch events are inspected strictly in memory to decide whether to discard the event, increment aggregate blocked counters (`blocked_keys`, `blocked_pointer`, `blocked_touches`), or detect unlock triggers (`⌃⌥⌘U` / button hold).
- **No network communication**: TKClean does not open outbound network connections or collect telemetry.
- **Automatic cleanup**: Stopping cleaning mode or exiting the app immediately stops the `CGEventTap` and releases the `IOPMAssertion` display-sleep lock.

## Reporting a Vulnerability

If you discover a security or lockout vulnerability (for example, an edge case where inputs remain trapped after exit or an unsafe permission handling issue), please report it responsibly:

1. **Do not** publish exploit details publicly before a fix is available.
2. Open a private security advisory on GitHub (**Security → Advisories → Report a vulnerability**) or contact the repository maintainer directly.
3. Include macOS version, hardware model, and clear reproduction steps.
