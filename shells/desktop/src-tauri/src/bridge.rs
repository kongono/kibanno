use std::sync::Arc;
use std::sync::atomic::Ordering;

use kibanno_protocol::{
    BridgeErrorCode, BridgeRequest, BridgeResponse, Capability,
};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State, Webview, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::ShellState;

/// Zero-trust Tauri IPC command executing all Kibanno Protocol v1 bridge requests.
#[tauri::command]
pub fn kibanno_bridge(
    app: AppHandle,
    webview: Webview,
    state: State<'_, Arc<ShellState>>,
    request: BridgeRequest,
) -> BridgeResponse {
    // 1. Read authoritative caller URL directly from the native WebView (cannot be forged by JS)
    let caller_url = match webview.url() {
        Ok(u) => u.to_string(),
        Err(_) => {
            return BridgeResponse::err(
                request.id,
                BridgeErrorCode::OriginDenied,
                "unable to verify caller origin",
            );
        }
    };

    // 2. Enforce pinned origin, constant-time 256-bit session nonce, capability ACL, and typed action allowlist
    if let Err(denied) = state.bridge_guard.authorize(&caller_url, &request) {
        return denied;
    }

    // 3. Dispatch strictly typed OS handlers
    match request.capability {
        Capability::Device => handle_device(&state, &request),
        Capability::Network => BridgeResponse::ok(request.id, json!({ "online": true })),
        Capability::Haptics => BridgeResponse::ok(
            request.id,
            json!({ "supported": false, "platform": "desktop" }),
        ),
        Capability::Navigation => handle_navigation(&app, &webview, &state, &request),
        Capability::DesktopWindow => handle_desktop_window(&app, &webview, &state, &request),
        Capability::DesktopNotifications => handle_desktop_notifications(&app, &request),
        Capability::DesktopTray => handle_desktop_tray(&app, &request),
        Capability::Keychain => handle_keychain(&state, &request),
        Capability::Share => handle_share(&app, &request),
        Capability::Clipboard => handle_clipboard(&app, &request),
        Capability::Biometrics | Capability::Push | Capability::Qr => BridgeResponse::err(
            request.id,
            BridgeErrorCode::Unavailable,
            format!(
                "capability '{}' is not supported on desktop shell",
                request.capability.as_str()
            ),
        ),
    }
}

fn handle_device(state: &ShellState, req: &BridgeRequest) -> BridgeResponse {
    BridgeResponse::ok(
        req.id.clone(),
        json!({
            "platform": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "form_factor": "desktop",
            "chrome": "native",
            "app_id": state.manifest.app.id,
            "app_name": state.manifest.app.name,
            "app_version": state.manifest.app.version,
            "vault_assets": state.vault.len()
        }),
    )
}

fn handle_navigation(
    app: &AppHandle,
    webview: &Webview,
    state: &ShellState,
    req: &BridgeRequest,
) -> BridgeResponse {
    match req.action.as_str() {
        "open_external" => {
            let Some(raw) = payload_str(&req.payload, "url") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'url'");
            };
            let Ok(parsed) = Url::parse(raw) else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "invalid URL");
            };
            if parsed.scheme() != "https" && parsed.scheme() != "http" {
                return BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InvalidPayload,
                    "only http(s) URLs may be opened externally",
                );
            }
            match app.opener().open_url(parsed.as_str(), None::<&str>) {
                Ok(()) => BridgeResponse::ok(req.id.clone(), json!({ "opened": true })),
                Err(e) => BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InternalError,
                    format!("open_external failed: {e}"),
                ),
            }
        }
        "push" | "replace" | "select_tab" => {
            let Some(raw) = payload_str(&req.payload, "url") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'url'");
            };
            let target = match resolve_pinned_target(state, raw) {
                Ok(u) => u,
                Err(msg) => return BridgeResponse::err(req.id.clone(), BridgeErrorCode::OriginDenied, msg),
            };
            let _ = webview.navigate(target);
            BridgeResponse::ok(req.id.clone(), json!({ "navigated": true }))
        }
        "set_title" => {
            let Some(title) = payload_str(&req.payload, "title") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'title'");
            };
            if let Some(win) = app.get_webview_window(webview.label()) {
                let _ = win.set_title(title);
            }
            BridgeResponse::ok(req.id.clone(), json!({ "updated": true }))
        }
        _ => BridgeResponse::ok(req.id.clone(), json!({ "handled": true })),
    }
}

fn handle_desktop_window(
    app: &AppHandle,
    webview: &Webview,
    state: &ShellState,
    req: &BridgeRequest,
) -> BridgeResponse {
    let label = webview.label();
    match req.action.as_str() {
        "set_title" => {
            let Some(title) = payload_str(&req.payload, "title") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'title'");
            };
            if let Some(win) = app.get_webview_window(label) {
                let _ = win.set_title(title);
            }
            BridgeResponse::ok(req.id.clone(), json!({ "title": title }))
        }
        "focus" => {
            if let Some(win) = app.get_webview_window(label) {
                let _ = win.show();
                let _ = win.set_focus();
            }
            BridgeResponse::ok(req.id.clone(), json!({ "focused": true }))
        }
        "minimize" => {
            if let Some(win) = app.get_webview_window(label) {
                let _ = win.minimize();
            }
            BridgeResponse::ok(req.id.clone(), json!({ "minimized": true }))
        }
        "toggle_fullscreen" => {
            if let Some(win) = app.get_webview_window(label) {
                let current = win.is_fullscreen().unwrap_or(false);
                let _ = win.set_fullscreen(!current);
                return BridgeResponse::ok(req.id.clone(), json!({ "fullscreen": !current }));
            }
            BridgeResponse::err(req.id.clone(), BridgeErrorCode::Unavailable, "window not found")
        }
        "open_window" => {
            let Some(raw) = payload_str(&req.payload, "url") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'url'");
            };
            let target = match resolve_pinned_target(state, raw) {
                Ok(u) => u,
                Err(msg) => return BridgeResponse::err(req.id.clone(), BridgeErrorCode::OriginDenied, msg),
            };
            let seq = state.child_counter.fetch_add(1, Ordering::Relaxed);
            let child_label = format!("kbn-win-{seq}");
            let title = payload_str(&req.payload, "title").unwrap_or(&state.manifest.app.name);
            let init_js = crate::build_init_script(state);
            match WebviewWindowBuilder::new(app, &child_label, WebviewUrl::External(target))
                .title(title)
                .inner_size(980.0, 720.0)
                .initialization_script(&init_js)
                .build()
            {
                Ok(_) => BridgeResponse::ok(req.id.clone(), json!({ "window": child_label })),
                Err(e) => BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InternalError,
                    format!("failed to open child window: {e}"),
                ),
            }
        }
        _ => BridgeResponse::err(req.id.clone(), BridgeErrorCode::UnknownAction, "unknown action"),
    }
}

fn handle_desktop_notifications(app: &AppHandle, req: &BridgeRequest) -> BridgeResponse {
    let title = payload_str(&req.payload, "title").unwrap_or("Notification");
    let body = payload_str(&req.payload, "body").unwrap_or("");
    match app.notification().builder().title(title).body(body).show() {
        Ok(()) => BridgeResponse::ok(req.id.clone(), json!({ "sent": true })),
        Err(e) => BridgeResponse::err(
            req.id.clone(),
            BridgeErrorCode::InternalError,
            format!("notification failed: {e}"),
        ),
    }
}

fn handle_desktop_tray(app: &AppHandle, req: &BridgeRequest) -> BridgeResponse {
    if let Some(tray) = app.tray_by_id("kibanno-tray") {
        if let Some(tip) = payload_str(&req.payload, "tooltip") {
            let _ = tray.set_tooltip(Some(tip));
        }
        return BridgeResponse::ok(req.id.clone(), json!({ "updated": true }));
    }
    BridgeResponse::err(req.id.clone(), BridgeErrorCode::Unavailable, "system tray is disabled")
}

fn handle_keychain(state: &ShellState, req: &BridgeRequest) -> BridgeResponse {
    let Some(key) = payload_str(&req.payload, "key") else {
        return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'key'");
    };
    if key.is_empty() || key.len() > 128 || !key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')) {
        return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "invalid keychain key");
    }

    let service = format!("kibanno.{}", state.manifest.app.id);
    let entry = match keyring::Entry::new(&service, key) {
        Ok(e) => e,
        Err(_) => {
            return BridgeResponse::err(
                req.id.clone(),
                BridgeErrorCode::InternalError,
                "OS credential store unavailable",
            );
        }
    };

    match req.action.as_str() {
        "set" => {
            let Some(val) = payload_str(&req.payload, "value") else {
                return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'value'");
            };
            match entry.set_password(val) {
                Ok(()) => BridgeResponse::ok(req.id.clone(), json!({ "stored": true })),
                Err(_) => BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InternalError,
                    "failed to store secret in OS credential vault",
                ),
            }
        }
        "get" => match entry.get_password() {
            Ok(secret) => BridgeResponse::ok(req.id.clone(), json!({ "found": true, "value": secret })),
            Err(keyring::Error::NoEntry) => BridgeResponse::ok(req.id.clone(), json!({ "found": false, "value": null })),
            Err(_) => BridgeResponse::err(
                req.id.clone(),
                BridgeErrorCode::InternalError,
                "failed to read secret from OS credential vault",
            ),
        },
        "delete" => match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => BridgeResponse::ok(req.id.clone(), json!({ "deleted": true })),
            Err(_) => BridgeResponse::err(
                req.id.clone(),
                BridgeErrorCode::InternalError,
                "failed to delete secret from OS credential vault",
            ),
        },
        _ => BridgeResponse::err(req.id.clone(), BridgeErrorCode::UnknownAction, "unknown keychain action"),
    }
}

fn handle_share(app: &AppHandle, req: &BridgeRequest) -> BridgeResponse {
    let Some(raw) = payload_str(&req.payload, "url") else {
        return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "missing 'url'");
    };
    let Ok(parsed) = Url::parse(raw) else {
        return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "invalid share URL");
    };
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return BridgeResponse::err(req.id.clone(), BridgeErrorCode::InvalidPayload, "only http(s) URLs may be shared");
    }
    let _ = app.opener().open_url(parsed.as_str(), None::<&str>);
    BridgeResponse::ok(req.id.clone(), json!({ "shared": true }))
}

fn handle_clipboard(app: &AppHandle, req: &BridgeRequest) -> BridgeResponse {
    match req.action.as_str() {
        "write" => {
            let Some(text) = payload_str(&req.payload, "text") else {
                return BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InvalidPayload,
                    "missing 'text'",
                );
            };
            if text.len() > 65_536 {
                return BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InvalidPayload,
                    "clipboard payload exceeds 64 KiB limit",
                );
            }
            match app.clipboard().write_text(text) {
                Ok(()) => BridgeResponse::ok(req.id.clone(), json!({ "copied": true })),
                Err(_) => BridgeResponse::err(
                    req.id.clone(),
                    BridgeErrorCode::InternalError,
                    "failed to write system clipboard",
                ),
            }
        }
        "read" => match app.clipboard().read_text() {
            Ok(text) => BridgeResponse::ok(req.id.clone(), json!({ "text": text })),
            Err(_) => BridgeResponse::ok(req.id.clone(), json!({ "text": "" })),
        },
        _ => BridgeResponse::err(
            req.id.clone(),
            BridgeErrorCode::UnknownAction,
            "unknown clipboard action",
        ),
    }
}

fn resolve_pinned_target(state: &ShellState, raw: &str) -> Result<Url, String> {
    let target = if raw.starts_with('/') {
        let base = state
            .manifest
            .resolved_start_url()
            .map_err(|e| e.to_string())?;
        base.join(raw).map_err(|_| "invalid relative path".to_owned())?
    } else {
        Url::parse(raw).map_err(|_| "invalid URL".to_owned())?
    };

    if !state.origins.is_allowed(&target) {
        return Err("target URL is not on a pinned origin".to_owned());
    }
    Ok(target)
}

fn payload_str<'a>(payload: &'a Value, key: &str) -> Option<&'a str> {
    payload.get(key).and_then(Value::as_str)
}
