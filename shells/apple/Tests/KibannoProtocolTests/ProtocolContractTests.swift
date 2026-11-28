import Foundation
import Testing
@testable import KibannoProtocol

private func loadGoldenVector(_ name: String) throws -> String {
    let thisFile = URL(fileURLWithPath: #filePath)
    // Tests/KibannoProtocolTests/ProtocolContractTests.swift -> shells/apple -> kibanno/spec/vectors
    let repoRoot = thisFile
        .deletingLastPathComponent()
        .deletingLastPathComponent()
        .deletingLastPathComponent()
        .deletingLastPathComponent()
        .deletingLastPathComponent()
    let vectorURL = repoRoot.appendingPathComponent("spec/vectors/\(name)")
    return try String(contentsOf: vectorURL, encoding: .utf8)
}

@Test("Golden BidByLink vector matches Rust & Kotlin parity across iPhone, iPad, and Desktop")
func goldenBidByLinkParity() throws {
    let manifest = try KibannoManifest.fromJSONString(try loadGoldenVector("valid-bidbylink.json"))
    #expect(manifest.app.id == "com.bidbylink.app")
    #expect(manifest.navigation.tabs.count == 4)

    let resolver = try RouteResolver.fromManifest(manifest)

    let lotURL = URL(string: "https://bidbylink.com/lots/42")!
    #expect(resolver.resolve(lotURL, formFactor: .phone).presentation == .push)
    #expect(resolver.resolve(lotURL, formFactor: .tablet).presentation == .detail)
    #expect(resolver.resolve(lotURL, formFactor: .desktop).presentation == .detail)

    let bidURL = URL(string: "https://bidbylink.com/lots/42/bid")!
    #expect(resolver.resolve(bidURL, formFactor: .phone).presentation == .sheet)
    #expect(resolver.resolve(bidURL, formFactor: .tablet).presentation == .modal)

    let shortURL = URL(string: "https://bbl.to/x8K2")!
    let shortRes = resolver.resolve(shortURL, formFactor: .phone)
    #expect(shortRes.presentation == .push)
    #expect(shortRes.title == "Short Link")

    let scanURL = URL(string: "https://bidbylink.com/scan-login")!
    let scanRes = resolver.resolve(scanURL, formFactor: .phone)
    #expect(scanRes.presentation == .native)
    #expect(scanRes.nativeScreen == "QrLoginScanner")

    let evilURL = URL(string: "https://evil.example/lots/42")!
    #expect(resolver.resolve(evilURL, formFactor: .phone).presentation == .external)
    #expect(resolver.resolve(evilURL, formFactor: .tablet).presentation == .external)
}

@Test("Invalid origin bypass vector fails closed")
func invalidOriginBypassVector() throws {
    let raw = try loadGoldenVector("invalid-origin-bypass.json")
    #expect(throws: ProtocolError.self) {
        _ = try KibannoManifest.fromJSONString(raw)
    }
}

@Test("OriginPolicy blocks smuggling, wildcards, and non-HTTP schemes")
func originPolicySecurity() throws {
    #expect(throws: ProtocolError.self) {
        _ = try OriginPolicy.parse(["https://*.bidbylink.com"])
    }

    let policy = try OriginPolicy.parse(["https://bidbylink.com", "http://127.0.0.1:8787"])
    #expect(policy.isAllowedString("https://bidbylink.com/lots/1"))
    #expect(policy.isAllowedString("https://BIDBYLINK.COM.:443/lots/1"))
    #expect(policy.isAllowedString("http://127.0.0.1:8787/"))

    #expect(!policy.isAllowedString("http://bidbylink.com/lots/1"))
    #expect(!policy.isAllowedString("https://bidbylink.com.evil.com/"))
    #expect(!policy.isAllowedString("https://user:pass@bidbylink.com/"))
    #expect(!policy.isAllowedString("javascript:alert(1)"))
    #expect(!policy.isAllowedString("file:///etc/passwd"))
    #expect(!policy.isAllowedString("http://127.0.0.1:9999/"))
}

@Test("Zero-trust BridgeGuard enforces origin, nonce, capability, and action allowlist")
func bridgeGuardSecurity() throws {
    let manifest = try KibannoManifest.fromJSONString(try loadGoldenVector("valid-bidbylink.json"))
    let nonce = "kbn_nonce_0123456789abcdef0123456789abcdef"
    let guardGate = try BridgeGuard.fromManifest(manifest, sessionNonce: nonce)

    let valid = BridgeRequest(
        id: "req-1",
        nonce: nonce,
        capability: .haptics,
        action: "impact",
        payload: ["style": .string("medium")]
    )
    #expect(guardGate.authorize(callerURL: "https://bidbylink.com/lots/42", request: valid) == nil)

    let badOrigin = guardGate.authorize(callerURL: "https://phishing.example/lots/42", request: valid)
    #expect(badOrigin?.error?.code == .originDenied)

    let badNonce = guardGate.authorize(
        callerURL: "https://bidbylink.com/lots/42",
        request: BridgeRequest(id: "req-2", nonce: "kbn_wrong_0000000000000000000000", capability: .haptics, action: "impact")
    )
    #expect(badNonce?.error?.code == .invalidNonce)

    let badCap = guardGate.authorize(
        callerURL: "https://bidbylink.com/lots/42",
        request: BridgeRequest(id: "req-3", nonce: nonce, capability: .push, action: "get_token")
    )
    #expect(badCap?.error?.code == .capabilityDenied)

    let badAction = guardGate.authorize(
        callerURL: "https://bidbylink.com/lots/42",
        request: BridgeRequest(id: "req-4", nonce: nonce, capability: .haptics, action: "exec_shell")
    )
    #expect(badAction?.error?.code == .unknownAction)
}

@Test("AssetVault verifies SHA-384 integrity and rejects tampering")
func assetVaultIntegrity() throws {
    let css = Data(":root { --z-accent: oklch(0.62 0.22 260); }".utf8)
    let sri = AssetVault.computeSHA384SRI(css)
    #expect(AssetVault.verifySHA384SRI(css, expectedSRI: sri))

    let cfg = VaultConfig(
        enabled: true,
        assets: [
            VaultAsset(
                urlPath: "/assets/zokeibi.css",
                localFile: "zokeibi.css",
                sha384: sri,
                contentType: "text/css; charset=utf-8"
            ),
        ]
    )
    let vault = try AssetVault.load(config: cfg) { $0 == "zokeibi.css" ? css : nil }
    #expect(vault.count == 1)
    #expect(vault.get("/assets/zokeibi.css?v=99")?.bytes == css)

    #expect(throws: ProtocolError.self) {
        _ = try AssetVault.load(config: cfg) { _ in Data("/* tampered */".utf8) }
    }
}
