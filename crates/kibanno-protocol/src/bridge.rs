use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::ProtocolError;
use crate::manifest::{Capability, KibannoManifest, PROTOCOL_VERSION};
use crate::origin::OriginPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BridgeErrorCode {
    OriginDenied,
    InvalidNonce,
    CapabilityDenied,
    UnknownAction,
    InvalidPayload,
    Unavailable,
    UserCancelled,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeError {
    pub code: BridgeErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeRequest {
    pub v: u32,
    pub id: String,
    pub nonce: String,
    pub capability: Capability,
    pub action: String,
    #[serde(default = "default_empty_object")]
    pub payload: Value,
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub v: u32,
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<BridgeError>,
}

impl BridgeResponse {
    pub fn ok(id: impl Into<String>, data: Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id: id.into(),
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(id: impl Into<String>, code: BridgeErrorCode, message: impl Into<String>) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id: id.into(),
            ok: false,
            data: None,
            error: Some(BridgeError {
                code,
                message: message.into(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEvent {
    pub v: u32,
    pub event: String,
    pub data: Value,
}

impl BridgeEvent {
    pub fn new(event: impl Into<String>, data: Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            event: event.into(),
            data,
        }
    }
}

/// Zero-trust runtime gate executed before any native OS capability handler runs.
///
/// Enforces:
/// 1. Caller `WebView` URL belongs to a pinned origin.
/// 2. Protocol version matches v1.
/// 3. Session nonce matches in constant time.
/// 4. Requested capability is declared in `kibanno.json`.
/// 5. Requested action is in the strict typed allowlist for that capability.
/// 6. Payload is a JSON object.
#[derive(Debug, Clone)]
pub struct BridgeGuard {
    origins: OriginPolicy,
    capabilities: Vec<Capability>,
    session_nonce: String,
}

impl BridgeGuard {
    pub fn from_manifest(
        manifest: &KibannoManifest,
        session_nonce: impl Into<String>,
    ) -> Result<Self, ProtocolError> {
        let origins = OriginPolicy::from_manifest(manifest)?;
        Ok(Self {
            origins,
            capabilities: manifest.capabilities.clone(),
            session_nonce: session_nonce.into(),
        })
    }

    pub fn authorize(&self, caller_url: &str, request: &BridgeRequest) -> Result<(), BridgeResponse> {
        if !self.origins.is_allowed_str(caller_url) {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::OriginDenied,
                "bridge call denied: caller origin is not pinned",
            ));
        }

        if request.v != PROTOCOL_VERSION {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::InvalidPayload,
                "unsupported bridge protocol version",
            ));
        }

        if request.nonce.len() < 16 || !constant_time_eq(request.nonce.as_bytes(), self.session_nonce.as_bytes()) {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::InvalidNonce,
                "invalid bridge session nonce",
            ));
        }

        if !self.capabilities.contains(&request.capability) {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::CapabilityDenied,
                format!(
                    "capability '{}' is not enabled in kibanno.json",
                    request.capability.as_str()
                ),
            ));
        }

        if !request.capability.allowed_actions().contains(&request.action.as_str()) {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::UnknownAction,
                format!(
                    "action '{}' is not allowed for capability '{}'",
                    request.action,
                    request.capability.as_str()
                ),
            ));
        }

        if !request.payload.is_object() {
            return Err(BridgeResponse::err(
                request.id.clone(),
                BridgeErrorCode::InvalidPayload,
                "bridge payload must be a JSON object",
            ));
        }

        Ok(())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
