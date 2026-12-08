# TKClean — Open-Source macOS Keyboard, Trackpad & Touch Display Cleaning Lock

[![Release](https://img.shields.io/github/v/release/Teddir/tkclean?include_prereleases&label=Release)](https://github.com/Teddir/tkclean/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Teddir/tkclean/total?label=Downloads)](https://github.com/Teddir/tkclean/releases)
[![macOS CI](https://github.com/Teddir/tkclean/actions/workflows/ci.yml/badge.svg)](https://github.com/Teddir/tkclean/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: macOS](https://img.shields.io/badge/Platform-macOS%2011%2B-black.svg)](#requirements)
[![Built with Tauri](https://img.shields.io/badge/Built%20with-Tauri%20v2%20%2B%20Rust-24C8DB.svg)](https://tauri.app/)

**TKClean** is a lightweight, open-source macOS utility (inspired by KeyboardCleanTool) that temporarily locks your **MacBook keyboard** (including modifier keys and the **Touch Bar**), and optionally your **trackpad, mouse, and PROLED XDR Touch Display**, while darkening all screens so dust and smudges become visible during cleaning.

Designed for safe daily cleaning without accidental keypresses, unintentional clicks, or getting locked out of your own Mac.

---

## Table of Contents

- [Key Features](#key-features)
- [Anti-Lockout Safeguards](#anti-lockout-safeguards)
- [Download & Install](#download--install)
- [Requirements](#requirements)
- [Build from Source](#build-from-source)
- [macOS Accessibility Permission](#macos-accessibility-permission)
- [Usage Guide](#usage-guide)
- [Architecture & How It Works](#architecture--how-it-works)
- [Project Structure](#project-structure)
- [Security & Privacy](#security--privacy)
- [Contributing](#contributing)
- [License](#license)

---

## Key Features

- **Keyboard & Touch Bar Lock**: Intercepts all alphanumeric keys, function keys, modifier keys (`⌘`, `⌥`, `⌃`, `⇧`, `Fn`, `Caps Lock`), system/media keys (`NX_SYSDEFINED`), and disables default Touch Bar strip controls while cleaning.
- **PROLED XDR Touch Display Lock**: Blocks direct screen touches (`NSEventTypeDirectTouch`), digitizer pointer/proximity events, and AppKit touch acceptance on screen overlays—without interfering with trackpad cursor movement.
- **Optional Trackpad & Mouse Lock**: Optionally freezes pointer movement, clicks, drags, and scroll events while still reading hardware button holds so you can safely unlock when finished.
- **Multi-Screen Darkening**: Covers every connected display (`NSScreen.screens`) with adjustable dark overlays (`50%`–`100%` opacity) so fingerprints, smudges, and dust stand out clearly.
- **Prevent Display Sleep**: Acquires a macOS `IOPMAssertion` (`PreventUserIdleDisplaySleep`) while cleaning so your display stays awake and evenly lit for inspection.
- **Floating Cleaning Status HUD**: Displays elapsed cleaning time, active locks, intercepted input counts, an optional auto-unlock countdown bar, and a live hold-to-unlock progress ring.
- **100% Local & Open Source**: Zero telemetry, zero network requests, and zero keylogging—blocked events are immediately discarded in memory.

---

## Anti-Lockout Safeguards

Unlike strict lock utilities that can trap users if an input device stops responding, TKClean ships with layered failsafes out of the box (each configurable in the UI):

| Safeguard | Default | Purpose |
| --- | --- | --- |
| **Trackpad & Mouse Lock** | `Off` | Keeps cursor movement and clicking free unless you explicitly need to wipe the trackpad. |
| **Auto-Unlock Safety Timer** | `60s` (`1m`) | Automatically restores all inputs when the timer expires (`30s`, `1m`, `2m`, `5m`, or `Off`). |
| **Emergency Failsafe Shortcut** | `On` (`⌃⌥⌘U`) | Four-key chord (`Control + Option + Command + U`) that unlocks immediately at any time. Can be disabled for strict no-keyboard-unlock mode. |
| **1-Click Unlock Button** | `On` | Shows an **Unlock Now** button on the Status HUD whenever Trackpad & Mouse lock is off. |
| **Hold-to-Unlock** | `1.5s` | Press and hold any physical trackpad or mouse button (`1.5s`, `2.5s`, or `4.0s`) anywhere—including when Trackpad & Mouse lock is active—verified via both `CGEventTap` and hardware HID state (`CGEventSourceButtonState`). |

---

## Download & Install

Pre-built macOS `.dmg` and `.app.zip` binaries are published on [**GitHub Releases**](https://github.com/Teddir/tkclean/releases/latest):

1. Download the latest `.dmg` (or `.app.zip`) from the [Releases page](https://github.com/Teddir/tkclean/releases/latest).
2. Open the `.dmg` and drag **TKClean.app** into your **Applications** folder.
3. Because community release builds are unsigned, macOS Gatekeeper may show an "unidentified developer" prompt on first launch:
   - Open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**, **or**
   - Run once in Terminal:
     ```bash
     xattr -cr /Applications/TKClean.app
     ```

---

## Requirements

- **Operating System**: macOS (Apple Silicon or Intel)
- **Accessibility Permission**: Required by macOS for `CGEventTapCreate` (`kCGHIDEventTap`)
- **Build Toolchain** (when building from source):
  - [Rust](https://www.rust-lang.org/tools/install) (`cargo`, `rustc`)
  - Xcode or Apple Command Line Tools (`xcode-select --install`)
  - `cargo-tauri` CLI (`cargo install tauri-cli --version "^2"`)

---

## Build from Source

1. **Clone the repository**

   ```bash
   git clone https://github.com/Teddir/tkclean.git
   cd tkclean
   ```

2. **Run tests**

   ```bash
   cargo test --manifest-path src-tauri/Cargo.toml
   ```

3. **Run in development mode**

   ```bash
   cargo tauri dev
   ```

4. **Build the macOS `.app` & `.dmg` bundles**

   ```bash
   cargo tauri build --bundles app,dmg
   ```

   Compiled artifacts will be generated under:
   - App bundle: `src-tauri/target/release/bundle/macos/TKClean.app`
   - Disk image: `src-tauri/target/release/bundle/dmg/TKClean_*.dmg`

> **Note for macOS Command Line Tools environments:** If `xcode-select` points to a non-default path or fails in restricted shells, prefix commands with `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.

---

## macOS Accessibility Permission

To intercept and discard hardware input globally before it reaches other apps, macOS requires **Accessibility** access:

1. Launch **TKClean**.
2. Click **Open Settings** in the top notice banner (or click the **Setup Required** status pill).
3. In **System Settings → Privacy & Security → Accessibility**, enable **TKClean**.
4. The status pill updates automatically to **Accessibility Ready**.

---

## Usage Guide

1. **Choose Input Locks**: Toggle **Keyboard & Touch Bar**, **PROLED XDR Touch Display**, and optionally **Trackpad & Mouse**.
2. **Adjust Display & Power**: Enable **Darken All Screens** and tune **Dimness** (`50%–100%`) to reveal smudges, and keep **Prevent Display Sleep** enabled.
3. **Configure Unlock & Failsafes**: Pick your **Auto-Unlock Timer**, **Hold Duration**, and whether to allow the **Emergency Shortcut (`⌃⌥⌘U`)** or **1-Click Unlock** button.
4. **Click Start Cleaning**: All screens dim, inputs lock, and the Status HUD appears with your live cleaning timer.
5. **Unlock**: Hold a trackpad or mouse button for the configured duration, click **Unlock Now** (when trackpad isn't locked), press `⌃⌥⌘U` (when enabled), or wait for the Auto-Unlock timer.

---

## Architecture & How It Works

TKClean pairs a **Tauri v2** frontend/backend with a native Objective-C macOS bridge compiled via `cc` in `src-tauri/build.rs`:

```mermaid
flowchart LR
    UI["Frontend UI (HTML/CSS/JS)<br/>Main Panel &amp; Status HUD"] <-->|Tauri Commands &amp; Events| Rust["Rust Backend (lib.rs / macos.rs)<br/>State Machine &amp; 33ms Monitor Loop"]
    Rust <-->|C FFI| ObjC["Native macOS Bridge (macos_clean.m)"]
    ObjC --> Tap["CoreGraphics CGEventTap<br/>Keyboard / Touch Bar / Touch / Mouse"]
    ObjC --> Shields["Cocoa NSWindow Shields<br/>Multi-Screen Dimming &amp; Empty NSTouchBar"]
    ObjC --> Power["IOKit IOPMAssertion<br/>PreventUserIdleDisplaySleep"]
```

- **Input Interception (`CGEventTap`)**: Runs on a dedicated `CFRunLoop` thread at `kCGHIDEventTap` and auto-re-enables if macOS sends `kCGEventTapDisabledByTimeout` or `kCGEventTapDisabledByUserInput`.
- **Trackpad vs. Touch Display Isolation**: Direct touchscreen/digitizer events (`NSEventTypeDirectTouch`, `kCGEventTabletPointer`, `kCGEventTabletProximity`) are isolated from trackpad pointer events (`NX_SUBTYPE_MOUSE_TOUCH`) so locking the touch display never freezes your trackpad.
- **Safe Cleanup on Exit**: `RunEvent::Exit` stops the event tap and releases the `IOPMAssertion` even if the application exits unexpectedly.

---

## Project Structure

```text
tkclean/
├── src/                        # Tauri frontend (Main control panel + Status HUD)
│   ├── index.html
│   ├── styles.css
│   └── main.js
├── src-tauri/
│   ├── build.rs                # Compiles Objective-C bridge & links macOS frameworks
│   ├── Cargo.toml
│   ├── tauri.conf.json         # Main & floating HUD window configuration
│   ├── capabilities/           # Tauri v2 window permissions
│   ├── native/
│   │   ├── macos_clean.h       # C FFI interface
│   │   └── macos_clean.m       # Cocoa, CoreGraphics, ApplicationServices & IOKit bridge
│   └── src/
│       ├── lib.rs              # Session state machine, Tauri commands & unit tests
│       ├── macos.rs            # Rust FFI bindings
│       └── main.rs             # Desktop entry point
├── .github/                    # GitHub Actions CI/Release & issue/PR templates
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
└── LICENSE                     # MIT License
```

---

## Security & Privacy

TKClean processes all keyboard, trackpad, mouse, and touch events **strictly in memory** solely to discard them while cleaning mode is active. Nothing is recorded, stored, or transmitted over any network. See [SECURITY.md](SECURITY.md) for details and vulnerability reporting instructions.

---

## Contributing

Contributions, bug reports, and macOS hardware compatibility feedback (Touch Bar MacBooks, PROLED XDR Touch Displays, external displays/trackpads) are warmly welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md) before opening a pull request.

---

## License

TKClean is open-source software licensed under the [MIT License](LICENSE).
