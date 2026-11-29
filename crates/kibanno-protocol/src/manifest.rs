use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::ProtocolError;
use crate::origin::OriginPolicy;

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormFactor {
    Phone,
    Tablet,
    Desktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColorScheme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    #[serde(rename = "navigation")]
    Navigation,
    #[serde(rename = "haptics")]
    Haptics,
    #[serde(rename = "biometrics")]
    Biometrics,
    #[serde(rename = "keychain")]
    Keychain,
    #[serde(rename = "push")]
    Push,
    #[serde(rename = "share")]
    Share,
    #[serde(rename = "clipboard")]
    Clipboard,
    #[serde(rename = "qr")]
    Qr,
    #[serde(rename = "device")]
    Device,
    #[serde(rename = "network")]
    Network,
    #[serde(rename = "desktop.tray")]
    DesktopTray,
    #[serde(rename = "desktop.window")]
    DesktopWindow,
    #[serde(rename = "desktop.notifications")]
    DesktopNotifications,
}

impl Capability {
    /// Allowed typed bridge actions for each capability.
    /// Any action outside this table fails closed with `UNKNOWN_ACTION`.
    pub fn allowed_actions(self) -> &'static [&'static str] {
        match self {
            Self::Navigation => &["push", "replace", "pop", "modal", "dismiss", "open_external", "select_tab", "set_title"],
            Self::Haptics => &["impact", "selection", "notification"],
            Self::Biometrics => &["is_available", "verify"],
            Self::Keychain => &["get", "set", "delete"],
            Self::Push => &["request_permission", "get_token", "set_badge"],
            Self::Share => &["open"],
            Self::Clipboard => &["write", "read"],
            Self::Qr => &["scan"],
            Self::Device => &["info"],
            Self::Network => &["status"],
            Self::DesktopTray => &["set_tooltip", "set_badge"],
            Self::DesktopWindow => &["set_title", "open_window", "focus", "minimize", "toggle_fullscreen"],
            Self::DesktopNotifications => &["notify"],
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Navigation => "navigation",
            Self::Haptics => "haptics",
            Self::Biometrics => "biometrics",
            Self::Keychain => "keychain",
            Self::Push => "push",
            Self::Share => "share",
            Self::Clipboard => "clipboard",
            Self::Qr => "qr",
            Self::Device => "device",
            Self::Network => "network",
            Self::DesktopTray => "desktop.tray",
            Self::DesktopWindow => "desktop.window",
            Self::DesktopNotifications => "desktop.notifications",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhoneChrome {
    #[default]
    BottomTabs,
    StackOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TabletChrome {
    #[default]
    Rail,
    SplitView,
    BottomTabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DesktopChrome {
    #[default]
    Sidebar,
    TopTabs,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    Push,
    Replace,
    Detail,
    Modal,
    Sheet,
    Window,
    External,
    Native,
}

fn default_version() -> String {
    "0.1.0".to_owned()
}

const fn default_true() -> bool {
    true
}

const fn default_push() -> Presentation {
    Presentation::Push
}

const fn default_replace() -> Presentation {
    Presentation::Replace
}

const fn default_width() -> u32 {
    1280
}

const fn default_height() -> u32 {
    820
}

const fn default_min_width() -> u32 {
    760
}

const fn default_min_height() -> u32 {
    540
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    pub start_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub color_scheme: ColorScheme,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavTab {
    pub id: String,
    pub label: String,
    pub path: String,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_endpoint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct NavigationConfig {
    #[serde(default)]
    pub phone: PhoneChrome,
    #[serde(default)]
    pub tablet: TabletChrome,
    #[serde(default)]
    pub desktop: DesktopChrome,
    #[serde(default)]
    pub tabs: Vec<NavTab>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteRule {
    pub pattern: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default = "default_push")]
    pub phone: Presentation,
    #[serde(default = "default_push")]
    pub tablet: Presentation,
    #[serde(default = "default_replace")]
    pub desktop: Presentation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_screen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default = "default_true")]
    pub pull_to_refresh: bool,
    #[serde(default = "default_true")]
    pub snapshot_cache: bool,
}

impl RouteRule {
    pub const fn presentation_for(&self, form_factor: FormFactor) -> Presentation {
        match form_factor {
            FormFactor::Phone => self.phone,
            FormFactor::Tablet => self.tablet,
            FormFactor::Desktop => self.desktop,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaultAsset {
    pub url_path: String,
    pub local_file: String,
    pub sha384: String,
    pub content_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaultConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub assets: Vec<VaultAsset>,
}

impl Default for VaultConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            assets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct DeepLinksConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_team_id: Option<String>,
    #[serde(default)]
    pub android_sha256_fingerprints: Vec<String>,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidecarMode {
    LocalFrankenphp,
    LocalPhp,
}

fn default_health_path() -> String {
    "/.well-known/kibanno.json".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidecarConfig {
    pub mode: SidecarMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    pub docroot: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub router_script: Option<String>,
    #[serde(default)]
    pub port: u16,
    #[serde(default = "default_health_path")]
    pub health_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopConfig {
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_min_width")]
    pub min_width: u32,
    #[serde(default = "default_min_height")]
    pub min_height: u32,
    #[serde(default)]
    pub tray: bool,
    #[serde(default = "default_true")]
    pub single_instance: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidecar: Option<SidecarConfig>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            min_width: default_min_width(),
            min_height: default_min_height(),
            tray: false,
            single_instance: true,
            sidecar: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KibannoManifest {
    pub protocol: u32,
    pub app: AppConfig,
    pub origins: Vec<String>,
    pub capabilities: Vec<Capability>,
    pub navigation: NavigationConfig,
    pub routes: Vec<RouteRule>,
    #[serde(default)]
    pub vault: VaultConfig,
    #[serde(default)]
    pub deep_links: DeepLinksConfig,
    #[serde(default)]
    pub desktop: DesktopConfig,
}

impl KibannoManifest {
    /// Parse and strictly validate a Kibanno Protocol v1 JSON manifest.
    pub fn from_json_str(raw: &str) -> Result<Self, ProtocolError> {
        let clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let manifest: Self =
            serde_json::from_str(clean).map_err(|e| ProtocolError::InvalidJson(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Resolve `app.start_url` against the primary pinned origin.
    pub fn resolved_start_url(&self) -> Result<Url, ProtocolError> {
        let policy = OriginPolicy::from_manifest(self)?;
        let raw = self.app.start_url.trim();
        let resolved = if raw.starts_with('/') {
            let primary = policy.primary_url().ok_or(ProtocolError::EmptyOrigins)?;
            primary.join(raw).map_err(|_| ProtocolError::StartUrlNotPinned {
                start_url: self.app.start_url.clone(),
            })?
        } else {
            Url::parse(raw).map_err(|_| ProtocolError::StartUrlNotPinned {
                start_url: self.app.start_url.clone(),
            })?
        };

        if !policy.is_allowed(&resolved) {
            return Err(ProtocolError::StartUrlNotPinned {
                start_url: self.app.start_url.clone(),
            });
        }
        Ok(resolved)
    }

    /// Validate all structural, security, and cross-field invariants.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedProtocol(self.protocol));
        }

        if !is_valid_app_id(&self.app.id) {
            return Err(ProtocolError::InvalidAppId(self.app.id.clone()));
        }

        let trimmed_name = self.app.name.trim();
        if trimmed_name.is_empty() || trimmed_name.chars().count() > 64 {
            return Err(ProtocolError::InvalidAppName);
        }

        // Validate pinned origins + start_url membership
        let _ = self.resolved_start_url()?;
        self.validate_tabs()?;
        self.validate_routes()?;
        self.validate_vault()?;
        self.validate_deep_links()?;
        self.validate_sidecar()?;

        Ok(())
    }

    fn validate_tabs(&self) -> Result<(), ProtocolError> {
        if self.navigation.tabs.len() > 8 {
            return Err(ProtocolError::InvalidTab {
                id: "tabs".to_owned(),
                reason: "maximum of 8 navigation tabs allowed".to_owned(),
            });
        }
        let mut seen_tabs = HashSet::new();
        for tab in &self.navigation.tabs {
            if !is_valid_identifier(&tab.id) {
                return Err(ProtocolError::InvalidTab {
                    id: tab.id.clone(),
                    reason: "id must match ^[a-z][a-z0-9_-]{0,31}$".to_owned(),
                });
            }
            if !seen_tabs.insert(tab.id.as_str()) {
                return Err(ProtocolError::InvalidTab {
                    id: tab.id.clone(),
                    reason: "duplicate tab id".to_owned(),
                });
            }
            if tab.label.trim().is_empty() || tab.label.chars().count() > 24 {
                return Err(ProtocolError::InvalidTab {
                    id: tab.id.clone(),
                    reason: "label must be 1..=24 characters".to_owned(),
                });
            }
            if !tab.path.starts_with('/') {
                return Err(ProtocolError::InvalidTab {
                    id: tab.id.clone(),
                    reason: "path must start with '/'".to_owned(),
                });
            }
        }
        Ok(())
    }

    fn validate_routes(&self) -> Result<(), ProtocolError> {
        for route in &self.routes {
            if !route.pattern.starts_with('/') {
                return Err(ProtocolError::InvalidRoute {
                    pattern: route.pattern.clone(),
                    reason: "pattern must start with '/'".to_owned(),
                });
            }
            let uses_native = route.phone == Presentation::Native
                || route.tablet == Presentation::Native
                || route.desktop == Presentation::Native;
            if uses_native {
                match route.native_screen.as_deref() {
                    Some(name) if is_valid_screen_name(name) => {}
                    _ => {
                        return Err(ProtocolError::InvalidRoute {
                            pattern: route.pattern.clone(),
                            reason: "native presentation requires a valid native_screen identifier"
                                .to_owned(),
                        });
                    }
                }
            }
            if matches!(route.phone, Presentation::Detail | Presentation::Window) {
                return Err(ProtocolError::InvalidRoute {
                    pattern: route.pattern.clone(),
                    reason: "phone presentation cannot be 'detail' or 'window'".to_owned(),
                });
            }
            if route.tablet == Presentation::Window {
                return Err(ProtocolError::InvalidRoute {
                    pattern: route.pattern.clone(),
                    reason: "tablet presentation cannot be 'window'".to_owned(),
                });
            }
            if route.desktop == Presentation::Sheet {
                return Err(ProtocolError::InvalidRoute {
                    pattern: route.pattern.clone(),
                    reason: "desktop presentation cannot be 'sheet' (use 'modal' or 'window')"
                        .to_owned(),
                });
            }
        }
        Ok(())
    }

    fn validate_vault(&self) -> Result<(), ProtocolError> {
        let mut seen_vault_paths = HashSet::new();
        for asset in &self.vault.assets {
            if !asset.url_path.starts_with('/') || asset.url_path.contains("..") {
                return Err(ProtocolError::InvalidVaultAsset {
                    url_path: asset.url_path.clone(),
                    reason: "url_path must start with '/' and must not contain '..'".to_owned(),
                });
            }
            if !seen_vault_paths.insert(asset.url_path.as_str()) {
                return Err(ProtocolError::InvalidVaultAsset {
                    url_path: asset.url_path.clone(),
                    reason: "duplicate vault url_path".to_owned(),
                });
            }
            if asset.local_file.trim().is_empty()
                || asset.local_file.contains("..")
                || asset.local_file.starts_with('/')
                || asset.local_file.starts_with('\\')
            {
                return Err(ProtocolError::InvalidVaultAsset {
                    url_path: asset.url_path.clone(),
                    reason: "local_file must be a relative path without '..'".to_owned(),
                });
            }
            if !is_valid_sha384_sri(&asset.sha384) {
                return Err(ProtocolError::InvalidVaultAsset {
                    url_path: asset.url_path.clone(),
                    reason: "sha384 must be a valid SRI string ('sha384-<64 base64 chars>')"
                        .to_owned(),
                });
            }
        }
        Ok(())
    }

    fn validate_deep_links(&self) -> Result<(), ProtocolError> {
        if let Some(team) = &self.deep_links.apple_team_id
            && (team.len() != 10
                || !team
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
        {
            return Err(ProtocolError::InvalidDeepLinks(
                "apple_team_id must be 10 uppercase alphanumeric characters".to_owned(),
            ));
        }
        for fp in &self.deep_links.android_sha256_fingerprints {
            if !is_valid_sha256_fingerprint(fp) {
                return Err(ProtocolError::InvalidDeepLinks(format!(
                    "invalid Android SHA-256 fingerprint '{fp}'"
                )));
            }
        }
        Ok(())
    }

    fn validate_sidecar(&self) -> Result<(), ProtocolError> {
        let Some(sc) = &self.desktop.sidecar else {
            return Ok(());
        };
        if sc.docroot.trim().is_empty() || sc.docroot.contains("..") {
            return Err(ProtocolError::InvalidSidecar(
                "docroot must be non-empty and must not contain '..'".to_owned(),
            ));
        }
        if let Some(bin) = &sc.binary
            && (bin.trim().is_empty() || bin.contains([';', '|', '&', '`', '$', '\n', '\r']))
        {
            return Err(ProtocolError::InvalidSidecar(
                "binary path contains forbidden characters".to_owned(),
            ));
        }
        if let Some(router) = &sc.router_script
            && (router.trim().is_empty() || router.contains(".."))
        {
            return Err(ProtocolError::InvalidSidecar(
                "router_script must be non-empty and must not contain '..'".to_owned(),
            ));
        }
        if sc.port != 0 && sc.port < 1024 {
            return Err(ProtocolError::InvalidSidecar(
                "port must be 0 (ephemeral) or >= 1024".to_owned(),
            ));
        }
        if !sc.health_path.starts_with('/') {
            return Err(ProtocolError::InvalidSidecar(
                "health_path must start with '/'".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn has_capability(&self, cap: Capability) -> bool {
        self.capabilities.contains(&cap)
    }
}

fn is_valid_app_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    parts.into_iter().all(|part| {
        !part.is_empty()
            && part.as_bytes()[0].is_ascii_lowercase()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

fn is_valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn is_valid_screen_name(value: &str) -> bool {
    value.len() >= 2
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_alphabetic()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn is_valid_sha384_sri(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("sha384-") else {
        return false;
    };
    rest.len() == 64
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
}

fn is_valid_sha256_fingerprint(fp: &str) -> bool {
    let parts: Vec<&str> = fp.split(':').collect();
    parts.len() == 32
        && parts
            .into_iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}
