# Contributing to TKClean

Thank you for your interest in improving **TKClean**! Contributions from the macOS and Rust/Tauri community help make hardware cleaning locks safer and compatible across more devices.

## Ways to Contribute

- **Report macOS hardware behavior**: Share test results on Apple Silicon / Intel MacBooks, Touch Bar models, PROLED XDR Touch Displays, external monitors, or third-party mice/trackpads.
- **Fix bugs or improve safety**: Enhance `CGEventTap` handling, multi-monitor shield behavior, or anti-lockout safeguards.
- **Improve UI/UX**: Keep changes consistent with the minimal native macOS dark aesthetic in `src/`.

## Development Setup

1. Fork the repository and clone your fork.
2. Ensure you have **Rust** (`rustup`), **Node.js**, **Xcode / Command Line Tools**, and **Tauri CLI v2** (`cargo install tauri-cli --version "^2"`).
3. Run checks before committing:

```bash
node --check src/main.js
cargo test --manifest-path src-tauri/Cargo.toml
cargo tauri build --debug --bundles app --no-sign
```

## Pull Request Guidelines

- Keep pull requests focused and concise.
- Add or update unit tests in `src-tauri/src/lib.rs` when changing settings sanitization, timers, or hold-to-unlock logic.
- Never add network telemetry, analytics, or keylogging behavior—events must only be inspected in memory to determine whether to discard or unlock.
- By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
