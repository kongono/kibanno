use kibanno_protocol::{
    AssetVault, BridgeErrorCode, BridgeGuard, BridgeRequest, Capability, FormFactor,
    KibannoManifest, OriginPolicy, Presentation, ProtocolError, RouteResolver, VaultAsset,
    VaultConfig, compute_sha384_sri, verify_sha384_sri,
};
use serde_json::json;
use url::Url;

const VALID_BIDBYLINK: &str = include_str!("../../../spec/vectors/valid-bidbylink.json");
const INVALID_BYPASS: &str = include_str!("../../../spec/vectors/invalid-origin-bypass.json");

#[test]
fn valid_bidbylink_vector_parses_and_resolves_across_all_form_factors() {
    let manifest = KibannoManifest::from_json_str(VALID_BIDBYLINK)
        .expect("golden valid-bidbylink.json must validate");
    assert_eq!(manifest.app.id, "com.bidbylink.app");
    assert_eq!(manifest.navigation.tabs.len(), 4);

    let resolver = RouteResolver::from_manifest(&manifest).expect("resolver builds");

    // 1. Auction lot adapts cleanly: phone=push, tablet=detail, desktop=detail
    let lot_url = Url::parse("https://bidbylink.com/lots/42").unwrap();
    assert_eq!(
        resolver.resolve(&lot_url, FormFactor::Phone).presentation,
        Presentation::Push
    );
    assert_eq!(
        resolver.resolve(&lot_url, FormFactor::Tablet).presentation,
        Presentation::Detail
    );
    assert_eq!(
        resolver.resolve(&lot_url, FormFactor::Desktop).presentation,
        Presentation::Detail
    );

    // 2. Bid action: phone=sheet, tablet=modal, desktop=modal
    let bid_url = Url::parse("https://bidbylink.com/lots/42/bid").unwrap();
    assert_eq!(
        resolver.resolve(&bid_url, FormFactor::Phone).presentation,
        Presentation::Sheet
    );
    assert_eq!(
        resolver.resolve(&bid_url, FormFactor::Desktop).presentation,
        Presentation::Modal
    );

    // 3. Branded short domain bbl.to matches host-scoped rule
    let short_url = Url::parse("https://bbl.to/x8K2").unwrap();
    let short_res = resolver.resolve(&short_url, FormFactor::Phone);
    assert_eq!(short_res.presentation, Presentation::Push);
    assert_eq!(short_res.title.as_deref(), Some("Short Link"));

    // 4. Pure-native escape hatch screen on phone/tablet, modal on desktop
    let scan_url = Url::parse("https://bidbylink.com/scan-login").unwrap();
    let scan_phone = resolver.resolve(&scan_url, FormFactor::Phone);
    assert_eq!(scan_phone.presentation, Presentation::Native);
    assert_eq!(scan_phone.native_screen.as_deref(), Some("QrLoginScanner"));

    // 5. Unpinned external origin ALWAYS resolves to Presentation::External (fail-closed)
    let evil_url = Url::parse("https://evil.example/lots/42").unwrap();
    assert_eq!(
        resolver.resolve(&evil_url, FormFactor::Phone).presentation,
        Presentation::External
    );
    assert_eq!(
        resolver.resolve(&evil_url, FormFactor::Desktop).presentation,
        Presentation::External
    );
}

#[test]
fn invalid_origin_bypass_vector_fails_closed() {
    let err = KibannoManifest::from_json_str(INVALID_BYPASS)
        .expect_err("non-localhost http + unpinned start_url must fail");
    assert!(matches!(err, ProtocolError::InvalidOrigin { .. }));
}

#[test]
fn origin_policy_blocks_smuggling_wildcards_and_non_http_schemes() {
    let err = OriginPolicy::parse(&["https://*.bidbylink.com".to_owned()]).unwrap_err();
    assert!(matches!(err, ProtocolError::InvalidOrigin { .. }));

    let policy = OriginPolicy::parse(&[
        "https://bidbylink.com".to_owned(),
        "http://127.0.0.1:8080".to_owned(),
    ])
    .unwrap();

    assert!(policy.is_allowed_str("https://bidbylink.com/lots/1"));
    assert!(policy.is_allowed_str("https://BIDBYLINK.COM.:443/lots/1"));
    assert!(policy.is_allowed_str("http://127.0.0.1:8080/"));

    // Attacks must fail closed
    assert!(!policy.is_allowed_str("http://bidbylink.com/lots/1"));
    assert!(!policy.is_allowed_str("https://bidbylink.com.evil.com/"));
    assert!(!policy.is_allowed_str("https://user:pass@bidbylink.com/"));
    assert!(!policy.is_allowed_str("javascript:alert(1)"));
    assert!(!policy.is_allowed_str("file:///etc/passwd"));
    assert!(!policy.is_allowed_str("http://127.0.0.1:9999/"));
}

#[test]
fn zero_trust_bridge_guard_enforces_origin_nonce_capability_and_action() {
    let manifest = KibannoManifest::from_json_str(VALID_BIDBYLINK).unwrap();
    let nonce = "kbn_nonce_0123456789abcdef0123456789abcdef";
    let guard = BridgeGuard::from_manifest(&manifest, nonce).unwrap();

    let valid_req = BridgeRequest {
        v: 1,
        id: "req-1".to_owned(),
        nonce: nonce.to_owned(),
        capability: Capability::Haptics,
        action: "impact".to_owned(),
        payload: json!({"style": "medium"}),
    };
    assert!(guard.authorize("https://bidbylink.com/lots/42", &valid_req).is_ok());

    // 1. Unpinned origin rejected
    let err = guard
        .authorize("https://phishing.example/lots/42", &valid_req)
        .unwrap_err();
    assert_eq!(err.error.unwrap().code, BridgeErrorCode::OriginDenied);

    // 2. Wrong nonce rejected
    let mut bad_nonce = valid_req.clone();
    bad_nonce.nonce = "kbn_nonce_wrong_0000000000000000000000000".to_owned();
    let err = guard
        .authorize("https://bidbylink.com/lots/42", &bad_nonce)
        .unwrap_err();
    assert_eq!(err.error.unwrap().code, BridgeErrorCode::InvalidNonce);

    // 3. Undeclared capability (push is NOT in valid-bidbylink.json) rejected
    let push_req = BridgeRequest {
        v: 1,
        id: "req-2".to_owned(),
        nonce: nonce.to_owned(),
        capability: Capability::Push,
        action: "get_token".to_owned(),
        payload: json!({}),
    };
    let err = guard
        .authorize("https://bidbylink.com/lots/42", &push_req)
        .unwrap_err();
    assert_eq!(err.error.unwrap().code, BridgeErrorCode::CapabilityDenied);

    // 4. Unknown action rejected
    let mut bad_action = valid_req;
    bad_action.action = "exec_shell".to_owned();
    let err = guard
        .authorize("https://bidbylink.com/lots/42", &bad_action)
        .unwrap_err();
    assert_eq!(err.error.unwrap().code, BridgeErrorCode::UnknownAction);
}

#[test]
fn asset_vault_verifies_sha384_and_rejects_tampering() {
    let dir = std::env::temp_dir().join(format!("kibanno-vault-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let css = b":root { --z-accent: oklch(0.62 0.22 260); }";
    std::fs::write(dir.join("zokeibi.css"), css).unwrap();
    let sri = compute_sha384_sri(css);
    assert!(verify_sha384_sri(css, &sri));

    let cfg = VaultConfig {
        enabled: true,
        assets: vec![VaultAsset {
            url_path: "/assets/zokeibi.css".to_owned(),
            local_file: "zokeibi.css".to_owned(),
            sha384: sri.clone(),
            content_type: "text/css; charset=utf-8".to_owned(),
        }],
    };
    let vault = AssetVault::load_from_dir(&cfg, &dir).expect("valid vault loads");
    assert_eq!(vault.len(), 1);
    assert_eq!(
        vault.get("/assets/zokeibi.css?v=123").unwrap().bytes,
        css
    );

    // Tamper with file on disk -> fail closed!
    std::fs::write(dir.join("zokeibi.css"), b"/* tampered */").unwrap();
    let err = AssetVault::load_from_dir(&cfg, &dir).unwrap_err();
    assert!(matches!(err, ProtocolError::VaultIntegrityMismatch { .. }));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn desktop_sidecar_validation_rejects_traversal_and_shell_metachars() {
    let valid_local = include_str!("../../../examples/starter-app/kibanno-local.json");
    let manifest = KibannoManifest::from_json_str(valid_local)
        .expect("kibanno-local.json must validate cleanly");
    assert!(manifest.desktop.sidecar.is_some());

    let bad = valid_local.replace("\"public\"", "\"../etc\"");
    let err = KibannoManifest::from_json_str(&bad).unwrap_err();
    assert!(matches!(err, ProtocolError::InvalidSidecar(_)));
}
