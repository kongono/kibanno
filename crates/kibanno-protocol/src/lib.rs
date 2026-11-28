//! # Kibanno Protocol v1
//!
//! Shared zero-trust protocol engine for all Kibanno shells (Desktop, Android, Apple) and CLI tools.
//! Implements manifest parsing/validation, fail-closed origin pinning, capability-scoped bridge ACLs,
//! tri-form-factor route presentation resolution, and SHA-384 embedded asset vault verification.

pub mod bridge;
pub mod error;
pub mod manifest;
pub mod origin;
pub mod router;
pub mod vault;

pub use bridge::{BridgeError, BridgeErrorCode, BridgeEvent, BridgeGuard, BridgeRequest, BridgeResponse};
pub use error::ProtocolError;
pub use manifest::{
    AppConfig, Capability, ColorScheme, DeepLinksConfig, DesktopChrome, DesktopConfig, FormFactor,
    KibannoManifest, NavTab, NavigationConfig, PhoneChrome, Presentation, RouteRule,
    SidecarConfig, SidecarMode, TabletChrome, VaultAsset, VaultConfig, PROTOCOL_VERSION,
};
pub use origin::OriginPolicy;
pub use router::{ResolvedRoute, RouteResolver};
pub use vault::{compute_sha384_sri, verify_sha384_sri, AssetVault};
