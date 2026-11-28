# Kibanno (*Kiban no* — 基盤の)

**Kibanno** is a modern, zero-legacy native shell framework built from the ground up for **Phones (iOS / Android)**, **Tablets (iPadOS / Android Tablet)**, and **Desktops (Windows / macOS / Linux)**.

It completes the Kongono ecosystem alongside **[Kongono](https://github.com/kongono/framework)** (pure PHP 8.5+ backend) and **[Zokeibi](https://github.com/kongono/zokeibi)** (zero-npm strict-CSP OKLCH UI), while remaining 100% stack-agnostic via the open **Kibanno Protocol v1** (`/.well-known/kibanno.json`).

## Core Architecture

- **Zero Legacy:** Rust 2024 + Tauri v2 (Desktop, ~5–12 MB binary, zero Electron), Kotlin 2 + Jetpack Compose Material 3 Adaptive (Android Phone & Tablet), Swift 6 + SwiftUI (iPhone & iPadOS), pure PHP 8.5+ adapter (`kongono/kibanno`).
- **True Adaptive Native Chrome:** Phone bottom tabs + push stack + sheets ↔ Tablet navigation rail / split-view ↔ Desktop OS menu bar + multi-window + system tray.
- **0 ms Perceived Transitions:** Embedded SHA-384 verified **Asset Vault** serves Zokeibi CSS/JS and Live 2.5 in-process with zero cellular download and zero white flash.
- **Zero-Trust, Capability-Scoped Bridge:** Fail-closed pinned origin allowlist, 256-bit per-session cryptographic nonce verified in constant time, strict CSP (`script-src 'self'`, zero `eval`), explicit capability ACLs, and hardware-backed OS Keychain / Keystore / Credential Vault.
- **Pure-Native Escape Hatch:** Bind individual routes to pure SwiftUI / Jetpack Compose screens (`#[NativeScreen('QrLoginScanner')]`) via `NativeScreenRegistry` (ships with a built-in `QrLoginScanner` paired with Kongono `QrLoginAuth`).
- **Unified Push Notifications:** Pure PHP 8.5+ zero-SDK `UnifiedPushDispatcher` (`ApnsDriver` ES256 HTTP/2, `FcmDriver` RS256 HTTP v1, `WebPushDriver` RFC 8292 VAPID with SSRF guard and automatic `410` unregister receipts).
- **Optional Local-First Desktop Sidecar:** Set `desktop.sidecar` (`local_frankenphp` or `local_php`) to bundle/spawn a loopback-pinned `127.0.0.1` server automatically inside Kibanno Desktop with deterministic shutdown on exit.

## Quick Start

```bash
# 1. Scaffold a Kibanno Protocol v1 manifest
cargo run -p kibanno-cli -- init --url https://bidbylink.com/

# 2. Verify toolchains, manifest invariants, asset vault hashes & live CSP
cargo run -p kibanno-cli -- doctor --manifest examples/starter-app/kibanno.json

# 3. Run automated zero-trust security & adaptive routing proofs
cargo run -p kibanno-cli -- prove --manifest examples/starter-app/kibanno.json

# 4. Launch Kibanno Desktop (Tauri v2), build Android (Phone & Tablet), or sync/build Apple (iPhone & iPadOS)
cargo run -p kibanno-cli -- dev --target desktop --manifest examples/starter-app/kibanno.json
cargo run -p kibanno-cli -- dev --target android --manifest examples/starter-app/kibanno.json
cargo run -p kibanno-cli -- dev --target ios --manifest examples/starter-app/kibanno.json
```

## Workspace Structure

- `spec/` — Kibanno Protocol v1 & Zero-Trust Bridge ABI v1 JSON Schemas + golden contract test vectors.
- `crates/kibanno-protocol/` — Shared Rust 2024 protocol validator, `OriginPolicy`, `RouteResolver`, `BridgeGuard`, and SHA-384 `AssetVault`.
- `crates/kibanno-cli/` — Single-binary `kibanno` CLI (`init`, `doctor`, `prove`, `vault-hash`, `dev`, `build`).
- `shells/desktop/` — Rust 2024 + Tauri v2 Desktop shell (Windows / macOS / Linux).
- `shells/android/` — Kotlin 2.1 + Jetpack Compose Material 3 Adaptive shell (Android Phone bottom tabs ↔ Tablet navigation rail & master-detail split view, Android Keystore AES-256-GCM, Biometrics, Haptics, Custom Tabs, App Links).
- `shells/apple/` — Swift 6 (strict concurrency) + SwiftUI Adaptive shell (iPhone `TabView` ↔ iPadOS `NavigationSplitView`, `WKWebView` + `WKURLSchemeHandler` SHA-384 asset vault, Apple Keychain, Face ID / Touch ID, Haptics, `SFSafariViewController`, Universal Links, XcodeGen template).
- `packages/php-kongono/` — Pure PHP 8.5+ `kongono/kibanno` adapter (`#[Native]`, `#[NativeTab]`, `#[NativeScreen]`, `/.well-known/kibanno.json`, Apple Universal Links, Android App Links, and `<6 KB` strict-CSP `/_kibanno/bridge.js`).
- `.github/workflows/ci.yml` — 5-platform CI matrix (Linux/Windows/macOS Rust + Tauri Desktop + PHP 8.5 + Android Compose + Apple Swift 6 iOS/iPadOS Simulator).
- `examples/starter-app/` — Live Kongono + Kibanno runnable demo app.
