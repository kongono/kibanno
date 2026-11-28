use std::collections::HashMap;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha384};

use crate::error::ProtocolError;
use crate::manifest::VaultConfig;

/// Compute a standard Subresource Integrity `sha384-<base64>` hash.
pub fn compute_sha384_sri(bytes: &[u8]) -> String {
    let digest = Sha384::digest(bytes);
    format!("sha384-{}", STANDARD.encode(digest))
}

/// Verify raw bytes against an expected `sha384-<base64>` SRI string in constant time.
pub fn verify_sha384_sri(bytes: &[u8], expected_sri: &str) -> bool {
    let actual = compute_sha384_sri(bytes);
    if actual.len() != expected_sri.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in actual.bytes().zip(expected_sri.bytes()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedAsset {
    pub content_type: String,
    pub sha384: String,
    pub bytes: Vec<u8>,
}

/// Verified in-memory static asset vault served at 0 ms by native shells.
#[derive(Debug, Clone, Default)]
pub struct AssetVault {
    assets: HashMap<String, LoadedAsset>,
}

impl AssetVault {
    /// Load and SHA-384 verify all assets declared in `vault` relative to `base_dir`.
    pub fn load_from_dir(vault: &VaultConfig, base_dir: &Path) -> Result<Self, ProtocolError> {
        if !vault.enabled {
            return Ok(Self::default());
        }

        let mut loaded = HashMap::with_capacity(vault.assets.len());
        for entry in &vault.assets {
            if entry.local_file.contains("..")
                || entry.local_file.starts_with('/')
                || entry.local_file.starts_with('\\')
            {
                return Err(ProtocolError::InvalidVaultAsset {
                    url_path: entry.url_path.clone(),
                    reason: "path traversal rejected".to_owned(),
                });
            }

            let full_path = base_dir.join(&entry.local_file);
            let bytes = std::fs::read(&full_path).map_err(|e| ProtocolError::InvalidVaultAsset {
                url_path: entry.url_path.clone(),
                reason: format!("unable to read '{}': {e}", entry.local_file),
            })?;

            if !verify_sha384_sri(&bytes, &entry.sha384) {
                return Err(ProtocolError::VaultIntegrityMismatch {
                    url_path: entry.url_path.clone(),
                });
            }

            loaded.insert(
                entry.url_path.clone(),
                LoadedAsset {
                    content_type: entry.content_type.clone(),
                    sha384: entry.sha384.clone(),
                    bytes,
                },
            );
        }

        Ok(Self { assets: loaded })
    }

    pub fn get(&self, url_path: &str) -> Option<&LoadedAsset> {
        // Strip query string (e.g. `/assets/zokeibi.css?v=abc` -> `/assets/zokeibi.css`)
        let clean = url_path.split('?').next().unwrap_or(url_path);
        self.assets.get(clean)
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
}
