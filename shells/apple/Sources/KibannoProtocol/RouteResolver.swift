import Foundation

public struct ResolvedRoute: Sendable, Equatable {
    public let presentation: Presentation
    public let nativeScreen: String?
    public let title: String?
    public let pullToRefresh: Bool
    public let snapshotCache: Bool
    public let matchedPattern: String?

    public init(
        presentation: Presentation,
        nativeScreen: String? = nil,
        title: String? = nil,
        pullToRefresh: Bool = true,
        snapshotCache: Bool = true,
        matchedPattern: String? = nil
    ) {
        self.presentation = presentation
        self.nativeScreen = nativeScreen
        self.title = title
        self.pullToRefresh = pullToRefresh
        self.snapshotCache = snapshotCache
        self.matchedPattern = matchedPattern
    }
}

/// Deterministic tri-form-factor route resolver. Non-pinned origins ALWAYS resolve to `.external`.
public struct RouteResolver: Sendable {
    private struct CompiledRule: Sendable {
        let rule: RouteRule
        let hostPattern: String?
        let pathPattern: String
    }

    private let origins: OriginPolicy
    private let rules: [CompiledRule]

    public static func fromManifest(_ manifest: KibannoManifest) throws -> RouteResolver {
        let origins = try OriginPolicy.fromManifest(manifest)
        let compiled = try manifest.routes.map { rule -> CompiledRule in
            let hostRegex = try rule.host.map { try compileHostPattern($0, routePattern: rule.pattern) }
            let pathRegex = try compilePathPattern(rule.pattern)
            return CompiledRule(rule: rule, hostPattern: hostRegex, pathPattern: pathRegex)
        }
        return RouteResolver(origins: origins, rules: compiled)
    }

    public func resolve(_ url: URL, formFactor: FormFactor) -> ResolvedRoute {
        guard origins.isAllowed(url) else {
            return ResolvedRoute(presentation: .external, pullToRefresh: false, snapshotCache: false)
        }

        var host = (URLComponents(url: url, resolvingAgainstBaseURL: true)?.host ?? "").lowercased()
        while host.hasSuffix(".") { host.removeLast() }
        let path = Self.normalizePath(url.path)

        for entry in rules {
            if let hp = entry.hostPattern, !matches(host, pattern: hp) {
                continue
            }
            if matches(path, pattern: entry.pathPattern) {
                return ResolvedRoute(
                    presentation: entry.rule.presentation(for: formFactor),
                    nativeScreen: entry.rule.nativeScreen,
                    title: entry.rule.title,
                    pullToRefresh: entry.rule.pullToRefresh,
                    snapshotCache: entry.rule.snapshotCache,
                    matchedPattern: entry.rule.pattern
                )
            }
        }

        let fallback: Presentation = (formFactor == .desktop) ? .replace : .push
        return ResolvedRoute(presentation: fallback)
    }

    public func resolveString(_ raw: String, formFactor: FormFactor) -> ResolvedRoute {
        guard let url = URL(string: raw.trimmingCharacters(in: .whitespacesAndNewlines)) else {
            return ResolvedRoute(presentation: .external, pullToRefresh: false, snapshotCache: false)
        }
        return resolve(url, formFactor: formFactor)
    }

    private static func normalizePath(_ path: String) -> String {
        if path.isEmpty || path == "/" { return "/" }
        var p = path
        while p.count > 1 && p.hasSuffix("/") { p.removeLast() }
        return p.hasPrefix("/") ? p : "/\(p)"
    }

    private static func compilePathPattern(_ pattern: String) throws -> String {
        let norm = normalizePath(pattern)
        let chars = Array(norm)
        var regex = "^"
        var i = 0
        while i < chars.count {
            if chars[i] == "{" {
                guard let end = findBalancedBrace(chars, start: i) else {
                    throw ProtocolError.invalidRoute(pattern: pattern, reason: "unclosed '{' in path pattern")
                }
                let inner = String(chars[(i + 1)..<end])
                if let colon = inner.firstIndex(of: ":") {
                    let constraint = String(inner[inner.index(after: colon)...])
                    regex += "(?:\(constraint))"
                } else {
                    regex += "[^/]+"
                }
                i = end + 1
            } else if chars[i] == "*" {
                regex += ".*"
                i += 1
            } else {
                regex += NSRegularExpression.escapedPattern(for: String(chars[i]))
                i += 1
            }
        }
        regex += "$"
        guard (try? NSRegularExpression(pattern: regex)) != nil else {
            throw ProtocolError.invalidRoute(pattern: pattern, reason: "invalid compiled path regex")
        }
        return regex
    }

    private static func compileHostPattern(_ host: String, routePattern: String) throws -> String {
        var clean = host.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        while clean.hasSuffix(".") { clean.removeLast() }
        let chars = Array(clean)
        var regex = "^"
        var i = 0
        while i < chars.count {
            if chars[i] == "{" {
                guard let end = findBalancedBrace(chars, start: i) else {
                    throw ProtocolError.invalidRoute(pattern: routePattern, reason: "unclosed '{' in host pattern")
                }
                let inner = String(chars[(i + 1)..<end])
                if let colon = inner.firstIndex(of: ":") {
                    let constraint = String(inner[inner.index(after: colon)...])
                    regex += "(?:\(constraint))"
                } else {
                    regex += "[a-z0-9](?:[a-z0-9-]*[a-z0-9])?"
                }
                i = end + 1
            } else {
                regex += NSRegularExpression.escapedPattern(for: String(chars[i]))
                i += 1
            }
        }
        regex += "$"
        guard (try? NSRegularExpression(pattern: regex)) != nil else {
            throw ProtocolError.invalidRoute(pattern: routePattern, reason: "invalid compiled host regex")
        }
        return regex
    }

    private static func findBalancedBrace(_ chars: [Character], start: Int) -> Int? {
        var depth = 0
        for j in start..<chars.count {
            if chars[j] == "{" {
                depth += 1
            } else if chars[j] == "}" {
                depth -= 1
                if depth == 0 { return j }
            }
        }
        return nil
    }
}
