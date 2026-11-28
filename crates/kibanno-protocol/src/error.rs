use thiserror::Error;

/// Nondisclosing protocol validation and runtime errors.
/// Never embed raw auth tokens, secrets, or session nonces in error variants.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("unsupported protocol version {0} (expected 1)")]
    UnsupportedProtocol(u32),

    #[error("invalid manifest JSON: {0}")]
    InvalidJson(String),

    #[error("invalid app id '{0}': must be reverse-DNS lowercase (e.g. com.bidbylink.app)")]
    InvalidAppId(String),

    #[error("invalid app name: must be 1..=64 non-blank characters")]
    InvalidAppName,

    #[error("origins allowlist cannot be empty")]
    EmptyOrigins,

    #[error("invalid pinned origin '{origin}': {reason}")]
    InvalidOrigin { origin: String, reason: String },

    #[error("start_url '{start_url}' is not allowed by pinned origins")]
    StartUrlNotPinned { start_url: String },

    #[error("invalid navigation tab '{id}': {reason}")]
    InvalidTab { id: String, reason: String },

    #[error("invalid route rule '{pattern}': {reason}")]
    InvalidRoute { pattern: String, reason: String },

    #[error("invalid vault asset '{url_path}': {reason}")]
    InvalidVaultAsset { url_path: String, reason: String },

    #[error("vault integrity mismatch for '{url_path}'")]
    VaultIntegrityMismatch { url_path: String },

    #[error("invalid deep link configuration: {0}")]
    InvalidDeepLinks(String),

    #[error("invalid desktop sidecar configuration: {0}")]
    InvalidSidecar(String),
}
