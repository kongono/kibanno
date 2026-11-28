use url::Url;

use crate::error::ProtocolError;
use crate::manifest::KibannoManifest;

/// Normalized scheme + host + effective port for strict fail-closed origin comparison.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PinnedOrigin {
    scheme: String,
    host: String,
    port: u16,
    raw_url: Url,
}

/// Fail-closed origin allowlist.
///
/// Rules:
/// - Only `https://` origins are allowed for remote hosts.
/// - Plain `http://` is strictly permitted ONLY for loopback development hosts
///   (`localhost`, `127.0.0.1`, `[::1]`).
/// - Wildcards (`*`), userinfo (`user:pass@`), paths, queries, and fragments are rejected.
/// - Any non-matching origin (or non-HTTP scheme such as `javascript:`, `data:`, `file:`) is denied.
#[derive(Debug, Clone)]
pub struct OriginPolicy {
    allowed: Vec<PinnedOrigin>,
}

impl OriginPolicy {
    pub fn from_manifest(manifest: &KibannoManifest) -> Result<Self, ProtocolError> {
        Self::parse(&manifest.origins)
    }

    pub fn parse(origins: &[String]) -> Result<Self, ProtocolError> {
        if origins.is_empty() {
            return Err(ProtocolError::EmptyOrigins);
        }

        let mut allowed = Vec::with_capacity(origins.len());
        for raw in origins {
            let trimmed = raw.trim();
            if trimmed.contains('*') {
                return Err(ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "wildcard origins are forbidden; pin exact origins".to_owned(),
                });
            }

            let parsed = Url::parse(trimmed).map_err(|e| ProtocolError::InvalidOrigin {
                origin: raw.clone(),
                reason: format!("malformed URL: {e}"),
            })?;

            let scheme = parsed.scheme().to_ascii_lowercase();
            if scheme != "https" && scheme != "http" {
                return Err(ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "only https:// (or loopback http://) origins are allowed".to_owned(),
                });
            }

            if !parsed.username().is_empty() || parsed.password().is_some() {
                return Err(ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "userinfo credentials are forbidden in origins".to_owned(),
                });
            }

            if (parsed.path() != "/" && !parsed.path().is_empty())
                || parsed.query().is_some()
                || parsed.fragment().is_some()
            {
                return Err(ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "origin must not contain path, query, or fragment".to_owned(),
                });
            }

            let host = parsed
                .host_str()
                .ok_or_else(|| ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "missing host".to_owned(),
                })?
                .trim_end_matches('.')
                .to_ascii_lowercase();

            if scheme == "http" && !is_loopback_host(&host) {
                return Err(ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "plain http:// is only permitted for localhost / 127.0.0.1 / [::1]"
                        .to_owned(),
                });
            }

            let port = parsed
                .port_or_known_default()
                .ok_or_else(|| ProtocolError::InvalidOrigin {
                    origin: raw.clone(),
                    reason: "cannot determine port".to_owned(),
                })?;

            allowed.push(PinnedOrigin {
                scheme,
                host,
                port,
                raw_url: parsed,
            });
        }

        Ok(Self { allowed })
    }

    pub fn primary_url(&self) -> Option<&Url> {
        self.allowed.first().map(|o| &o.raw_url)
    }

    /// Fail-closed check whether a URL belongs to one of the pinned origins.
    pub fn is_allowed(&self, url: &Url) -> bool {
        let scheme = url.scheme();
        if scheme != "https" && scheme != "http" {
            return false;
        }
        if !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        let Some(raw_host) = url.host_str() else {
            return false;
        };
        let host = raw_host.trim_end_matches('.').to_ascii_lowercase();
        let Some(port) = url.port_or_known_default() else {
            return false;
        };

        self.allowed
            .iter()
            .any(|o| o.scheme == scheme && o.host == host && o.port == port)
    }

    /// Parse a raw URL string and check pinned-origin membership (fails closed on parse error).
    pub fn is_allowed_str(&self, raw: &str) -> bool {
        Url::parse(raw).is_ok_and(|u| self.is_allowed(&u))
    }

    /// True if every pinned origin uses HTTPS (production readiness check).
    pub fn is_all_https(&self) -> bool {
        self.allowed.iter().all(|o| o.scheme == "https")
    }
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}
