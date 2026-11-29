#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod sidecar;

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use kibanno_protocol::{
    AssetVault, BridgeGuard, Capability, FormFactor, KibannoManifest, OriginPolicy, Presentation,
    RouteResolver,
};
use serde_json::json;
use sidecar::LocalSidecar;
use tauri::http::{Response as HttpResponse, StatusCode};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;
use url::Url;

pub struct ShellState {
    pub manifest: KibannoManifest,
    pub origins: OriginPolicy,
    pub resolver: RouteResolver,
    pub bridge_guard: BridgeGuard,
    pub vault: AssetVault,
    pub session_nonce: String,
    pub dev_mode: bool,
    pub child_counter: AtomicU64,
    pub sidecar: Mutex<Option<LocalSidecar>>,
}

fn generate_session_nonce() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| format!("CSPRNG failed: {e}"))?;
    let mut hex = String::with_capacity(68);
    hex.push_str("kbn_");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

fn load_manifest_and_dir() -> Result<(KibannoManifest, PathBuf), String> {
    if let Ok(env_path) = std::env::var("KIBANNO_MANIFEST") {
        let p = PathBuf::from(&env_path);
        let raw = std::fs::read_to_string(&p)
            .map_err(|e| format!("failed to read KIBANNO_MANIFEST '{}': {e}", p.display()))?;
        let manifest = KibannoManifest::from_json_str(&raw).map_err(|e| e.to_string())?;
        let dir = p.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf();
        return Ok((manifest, dir));
    }

    // Fallback: look for `kibanno.json` in cwd or embedded default starter manifest
    let cwd_manifest = PathBuf::from("kibanno.json");
    if cwd_manifest.exists() {
        let raw = std::fs::read_to_string(&cwd_manifest)
            .map_err(|e| format!("failed to read kibanno.json: {e}"))?;
        let manifest = KibannoManifest::from_json_str(&raw).map_err(|e| e.to_string())?;
        return Ok((manifest, PathBuf::from(".")));
    }

    let fallback = include_str!("../../../../spec/vectors/valid-bidbylink.json");
    let manifest = KibannoManifest::from_json_str(fallback).map_err(|e| e.to_string())?;
    Ok((manifest, PathBuf::from(".")))
}

fn build_init_script(state: &ShellState) -> String {
    let platform = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };

    let allowed_origins = serde_json::to_string(&state.manifest.origins).unwrap_or_else(|_| "[]".to_owned());
    let caps: Vec<&str> = state
        .manifest
        .capabilities
        .iter()
        .map(|c| c.as_str())
        .collect();
    let caps_json = serde_json::to_string(&caps).unwrap_or_else(|_| "[]".to_owned());
    let nonce_json = serde_json::to_string(&state.session_nonce).unwrap_or_else(|_| "\"\"".to_owned());
    let dev_flag = if state.dev_mode { "true" } else { "false" };

    format!(
        r#"(function(){{
  "use strict";
  const allowed = {allowed_origins};
  if (!allowed.includes(window.location.origin)) return;
  window.__KIBANNO_ENV__ = Object.freeze({{
    platform: "{platform}",
    formFactor: "desktop",
    chrome: "native",
    nonce: {nonce_json},
    capabilities: Object.freeze({caps_json}),
    dev: {dev_flag}
  }});
  const root = document.documentElement;
  if (root) {{
    root.dataset.kibannoPlatform = "{platform}";
    root.dataset.kibannoFormFactor = "desktop";
    root.dataset.kibannoChrome = "native";
  }}
  window.addEventListener("offline", function() {{
    window.dispatchEvent(new CustomEvent("kibanno:network", {{ detail: {{ online: false }} }}));
  }});
  window.addEventListener("online", function() {{
    window.dispatchEvent(new CustomEvent("kibanno:network", {{ detail: {{ online: true }} }}));
  }});
}})();"#,
    )
}

fn run_boot_verification(state: &ShellState) -> Result<(), String> {
    let start = state.manifest.resolved_start_url().map_err(|e| e.to_string())?;
    let evil = Url::parse("https://evil.invalid/phish").map_err(|e| e.to_string())?;
    if state.origins.is_allowed(&evil) {
        return Err("origin pinning failed closed check".to_owned());
    }
    if state.resolver.resolve(&evil, FormFactor::Desktop).presentation != Presentation::External {
        return Err("external URL did not resolve to Presentation::External".to_owned());
    }
    let sidecar_active = state
        .sidecar
        .lock()
        .ok()
        .is_some_and(|guard| guard.is_some());
    let report = json!({
        "ok": true,
        "shell": "kibanno-desktop-tauri-v2",
        "app_id": state.manifest.app.id,
        "app_name": state.manifest.app.name,
        "start_url": start.as_str(),
        "pinned_origins": state.manifest.origins.len(),
        "capabilities": state.manifest.capabilities.len(),
        "tabs": state.manifest.navigation.tabs.len(),
        "vault_assets": state.vault.len(),
        "tray_enabled": state.manifest.desktop.tray && state.manifest.has_capability(Capability::DesktopTray),
        "sidecar_active": sidecar_active
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
    Ok(())
}

fn main() {
    let (mut manifest, base_dir) = match load_manifest_and_dir() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("kibanno-desktop startup error: {e}");
            std::process::exit(1);
        }
    };

    // Start optional offline-first local FrankenPHP / PHP sidecar strictly on 127.0.0.1
    let active_sidecar = if let Some(sc_cfg) = manifest.desktop.sidecar.clone() {
        match LocalSidecar::start(&sc_cfg, &base_dir) {
            Ok(sc) => {
                let sc_origin = sc.origin().to_owned();
                if !manifest.origins.contains(&sc_origin) {
                    manifest.origins.insert(0, sc_origin.clone());
                }
                manifest.app.start_url = format!("{sc_origin}/");
                Some(sc)
            }
            Err(e) => {
                eprintln!("kibanno-desktop sidecar startup failed: {e}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };

    let origins = OriginPolicy::from_manifest(&manifest).expect("validated manifest origins");
    let resolver = RouteResolver::from_manifest(&manifest).expect("validated manifest routes");
    let vault = AssetVault::load_from_dir(&manifest.vault, &base_dir)
        .expect("asset vault SHA-384 verification failed");
    let session_nonce = generate_session_nonce().expect("session nonce");
    let bridge_guard = BridgeGuard::from_manifest(&manifest, session_nonce.clone())
        .expect("bridge guard initialization");
    let dev_mode = std::env::var("KIBANNO_DEV").is_ok_and(|v| v == "1" || v == "true");

    let state = Arc::new(ShellState {
        manifest,
        origins,
        resolver,
        bridge_guard,
        vault,
        session_nonce,
        dev_mode,
        child_counter: AtomicU64::new(1),
        sidecar: Mutex::new(active_sidecar),
    });

    // Headless / CI boot verification mode
    if std::env::args().any(|a| a == "--verify-boot")
        || std::env::var("KIBANNO_VERIFY_BOOT").is_ok_and(|v| v == "1")
    {
        let res = run_boot_verification(&state);
        if let Ok(mut guard) = state.sidecar.lock()
            && let Some(mut sc) = guard.take()
        {
            sc.shutdown();
        }
        match res {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("verify-boot failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let vault_state = Arc::clone(&state);
    let setup_state = Arc::clone(&state);
    let exit_state = Arc::clone(&state);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Arc::clone(&state))
        .register_uri_scheme_protocol("kibanno-vault", move |_ctx, req| {
            let path = req.uri().path();
            if let Some(asset) = vault_state.vault.get(path) {
                HttpResponse::builder()
                    .status(StatusCode::OK)
                    .header("Content-Type", asset.content_type.as_str())
                    .header("Cache-Control", "public, max-age=31536000, immutable")
                    .header("X-Content-Type-Options", "nosniff")
                    .body(asset.bytes.clone())
                    .unwrap_or_else(|_| HttpResponse::new(Vec::new()))
            } else {
                HttpResponse::builder()
                    .status(StatusCode::NOT_FOUND)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(b"Asset not found in Kibanno Vault".to_vec())
                    .unwrap_or_else(|_| HttpResponse::new(Vec::new()))
            }
        })
        .invoke_handler(tauri::generate_handler![bridge::kibanno_bridge])
        .setup(move |app| {
            let start_url = setup_state
                .manifest
                .resolved_start_url()
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            let init_js = build_init_script(&setup_state);
            let nav_state = Arc::clone(&setup_state);
            let opener_handle = app.handle().clone();

            // Build native window pointed at start_url with fail-closed navigation pinning
            let _main = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(start_url))
                .title(&setup_state.manifest.app.name)
                .inner_size(
                    f64::from(setup_state.manifest.desktop.width),
                    f64::from(setup_state.manifest.desktop.height),
                )
                .min_inner_size(
                    f64::from(setup_state.manifest.desktop.min_width),
                    f64::from(setup_state.manifest.desktop.min_height),
                )
                .initialization_script(&init_js)
                .on_navigation(move |url| {
                    let resolved = nav_state.resolver.resolve(url, FormFactor::Desktop);
                    if resolved.presentation == Presentation::External {
                        let _ = opener_handle.opener().open_url(url.as_str(), None::<&str>);
                        return false;
                    }
                    true
                })
                .build()?;

            // Native OS Menu Bar built from Kibanno navigation tabs
            let reload = MenuItem::with_id(app, "kbn_reload", "Reload", true, Some("CmdOrCtrl+R"))?;
            let quit = MenuItem::with_id(app, "kbn_quit", "Quit", true, Some("CmdOrCtrl+Q"))?;
            let app_submenu = Submenu::with_items(
                app,
                &setup_state.manifest.app.name,
                true,
                &[&reload, &PredefinedMenuItem::separator(app)?, &quit],
            )?;

            let mut nav_items: Vec<MenuItem<tauri::Wry>> = Vec::new();
            for (idx, tab) in setup_state.manifest.navigation.tabs.iter().enumerate() {
                let accel = if idx < 9 {
                    Some(format!("CmdOrCtrl+{}", idx + 1))
                } else {
                    None
                };
                nav_items.push(MenuItem::with_id(
                    app,
                    format!("kbn_tab:{}", tab.path),
                    &tab.label,
                    true,
                    accel.as_deref(),
                )?);
            }
            let nav_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = nav_items
                .iter()
                .map(|m| m as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
                .collect();
            let nav_submenu = Submenu::with_items(app, "Navigate", true, &nav_refs)?;
            let menu = Menu::with_items(app, &[&app_submenu, &nav_submenu])?;
            app.set_menu(menu)?;

            let menu_state = Arc::clone(&setup_state);
            app.on_menu_event(move |handle, event| {
                let id = event.id().as_ref();
                if id == "kbn_quit" {
                    handle.exit(0);
                } else if id == "kbn_reload" {
                    if let Some(win) = handle.get_webview_window("main") {
                        let _ = win.eval("window.location.reload()");
                    }
                } else if let Some(path) = id.strip_prefix("kbn_tab:")
                    && let Ok(base) = menu_state.manifest.resolved_start_url()
                    && let Ok(target) = base.join(path)
                    && menu_state.origins.is_allowed(&target)
                    && let Some(win) = handle.get_webview_window("main")
                {
                    let _ = win.navigate(target);
                }
            });

            // Optional OS System Tray when enabled in manifest + capability ACL
            if setup_state.manifest.desktop.tray
                && setup_state.manifest.has_capability(Capability::DesktopTray)
            {
                let show_item = MenuItem::with_id(app, "tray_show", "Show Window", true, None::<&str>)?;
                let quit_item = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;
                let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

                let mut tray_builder = TrayIconBuilder::with_id("kibanno-tray")
                    .tooltip(&setup_state.manifest.app.name)
                    .menu(&tray_menu)
                    .on_menu_event(|handle, event| match event.id().as_ref() {
                        "tray_show" => {
                            if let Some(win) = handle.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "tray_quit" => handle.exit(0),
                        _ => {}
                    });
                if let Some(icon) = app.default_window_icon() {
                    tray_builder = tray_builder.icon(icon.clone());
                }
                let _ = tray_builder.build(app);
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error building Kibanno Desktop shell");

    app.run(move |_handle, event| {
        if let RunEvent::Exit = event
            && let Ok(mut guard) = exit_state.sidecar.lock()
            && let Some(mut sc) = guard.take()
        {
            sc.shutdown();
        }
    });
}
