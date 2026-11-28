import Foundation

/// Fail-closed origin allowlist matching Rust `kibanno_protocol::OriginPolicy` and Kotlin `OriginPolicy` 1:1.
public struct OriginPolicy: Sendable {
    private struct PinnedOrigin: Sendable {
        let scheme: String
        let host: String
        let port: Int
        let rawURL: URL
    }

    private let allowed: [PinnedOrigin]

    public var primaryURL: URL? {
        allowed.first?.rawURL
    }

    public var isAllHTTPS: Bool {
        allowed.allSatisfy { $0.scheme == "https" }
    }

    public static func fromManifest(_ manifest: KibannoManifest) throws -> OriginPolicy {
        try parse(manifest.origins)
    }

    public static func parse(_ origins: [String]) throws -> OriginPolicy {
        guard !origins.isEmpty else {
            throw ProtocolError.emptyOrigins
        }

        var parsed: [PinnedOrigin] = []
        for raw in origins {
            let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.contains("*") {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "wildcard origins are forbidden; pin exact origins")
            }
            guard let components = URLComponents(string: trimmed), let url = components.url else {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "malformed URL")
            }
            let scheme = (components.scheme ?? "").lowercased()
            guard scheme == "https" || scheme == "http" else {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "only https:// (or loopback http://) origins are allowed")
            }
            guard components.user == nil, components.password == nil else {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "userinfo credentials are forbidden in origins")
            }
            let path = components.percentEncodedPath
            guard (path.isEmpty || path == "/"), components.query == nil, components.fragment == nil else {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "origin must not contain path, query, or fragment")
            }
            guard let rawHost = components.host, !rawHost.isEmpty else {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "missing host")
            }
            let host = normalizeHost(rawHost)
            if scheme == "http" && !isLoopback(host) {
                throw ProtocolError.invalidOrigin(origin: raw, reason: "plain http:// is only allowed for localhost / 127.0.0.1 / [::1]")
            }
            let port = effectivePort(scheme: scheme, explicitPort: components.port)
            parsed.append(PinnedOrigin(scheme: scheme, host: host, port: port, rawURL: url))
        }

        return OriginPolicy(allowed: parsed)
    }

    public func isAllowed(_ url: URL) -> Bool {
        guard let components = URLComponents(url: url, resolvingAgainstBaseURL: true) else {
            return false
        }
        let scheme = (components.scheme ?? "").lowercased()
        guard scheme == "https" || scheme == "http" else { return false }
        guard components.user == nil, components.password == nil else { return false }
        guard let rawHost = components.host, !rawHost.isEmpty else { return false }
        let host = normalizeHost(rawHost)
        let port = effectivePort(scheme: scheme, explicitPort: components.port)
        return allowed.contains { $0.scheme == scheme && $0.host == host && $0.port == port }
    }

    public func isAllowedString(_ raw: String) -> Bool {
        guard let url = URL(string: raw.trimmingCharacters(in: .whitespacesAndNewlines)) else {
            return false
        }
        return isAllowed(url)
    }

    private static func normalizeHost(_ host: String) -> String {
        var h = host.lowercased()
        while h.hasSuffix(".") { h.removeLast() }
        return h
    }

    private func normalizeHost(_ host: String) -> String {
        Self.normalizeHost(host)
    }

    private static func effectivePort(scheme: String, explicitPort: Int?) -> Int {
        if let p = explicitPort, p > 0 { return p }
        return scheme == "https" ? 443 : 80
    }

    private func effectivePort(scheme: String, explicitPort: Int?) -> Int {
        Self.effectivePort(scheme: scheme, explicitPort: explicitPort)
    }

    private static func isLoopback(_ host: String) -> Bool {
        host == "localhost" || host == "127.0.0.1" || host == "::1" || host == "[::1]"
    }
}
