# Kibanno v1 Engineering Policy

**Kibanno** (*Kiban no* — 基盤の, "foundation") is a modern, zero-legacy native shell framework built from the ground up for **Phones (iOS / Android)**, **Tablets (iPadOS / Android Tablet)**, and **Desktops (Windows / macOS / Linux)**.

It pairs natively with **Kongono** (PHP 8.5+ backend) and **Zokeibi** (zero-npm strict-CSP OKLCH UI), while remaining 100% stack-agnostic via the open **Kibanno Protocol v1** (`/.well-known/kibanno.json`).

## Core Principles

1. **Zero Legacy, Modern 2026+ Ground-Up Stack:**
   - Core protocol & CLI: **Rust 2024** (`#![forbid(unsafe_code)]`, strict Clippy `-D warnings`).
   - Desktop shell: **Rust 2024 + Tauri v2** (native OS WebView, ~5–12 MB binary, zero Electron/Node renderer).
   - Android Phone & Tablet shell: **Kotlin 2.x + Jetpack Compose + Material 3 Adaptive** (no legacy XML/Cordova).
   - Apple iPhone & iPadOS shell: **Swift 6 (strict concurrency) + SwiftUI** (no legacy UIKit/Obj-C).
   - Server adapter (`kongono/kibanno`): **Pure PHP 8.5+** (`strict_types=1`, `readonly` classes, attributes, zero Symfony).
2. **Zero-Trust, Capability-Scoped Native Bridge:**
   - **Pinned Origin Allowlist (Fail-Closed):** The native bridge MUST NEVER inject into or respond to non-pinned origins. External URLs open in the OS browser (`SFSafariViewController` / Chrome Custom Tabs / system browser).
   - **Per-Session Cryptographic Nonce + Strict CSP:** Every bridge call carries an explicit capability, typed action, validated payload, and session nonce. Never expose `eval`, raw shell exec, or unscoped filesystem access.
   - **Compiled-Out Unused Capabilities:** Undeclared capabilities are rejected at validation time and omitted from native builds.
   - **Hardware-Backed Secrets:** Auth tokens live in OS Keychain / Keystore / Credential Vault — never `localStorage`.
3. **0 ms Perceived Native Feel:**
   - Embedded static asset vault (SHA-384 verified) serves CSS/JS/fonts in-process with zero cellular round-trips and zero FOUC.
   - Native OS navigation chrome per form factor (Phone bottom tabs ↔ Tablet rail/split-view ↔ Desktop sidebar/menus/tray).
   - Graceful native offline/reconnecting overlay — never raw browser network error pages.
4. **Nondisclosing Diagnostics:**
   - Bridge errors, doctor checks, and crash logs separate safe public diagnostics from protected runtime secrets/tokens.
5. **Real-World Proof:**
   - Rust crates must pass `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.
   - PHP package must pass `composer analyse` (PHPStan Level 9 + strict), `composer test` (PHPUnit 13), and `composer cs` (PHP-CS-Fixer).
   - Every capability must be verified via `kibanno prove` against the live runnable `examples/starter-app`.
