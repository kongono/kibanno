import Foundation

public let kibannoProtocolVersion = 1

public enum ProtocolError: Error, Equatable, CustomStringConvertible, Sendable {
    case unsupportedProtocol(Int)
    case invalidJson(String)
    case invalidAppId(String)
    case invalidAppName
    case emptyOrigins
    case invalidOrigin(origin: String, reason: String)
    case startUrlNotPinned(String)
    case invalidTab(id: String, reason: String)
    case invalidRoute(pattern: String, reason: String)
    case invalidVaultAsset(urlPath: String, reason: String)
    case vaultIntegrityMismatch(urlPath: String)
    case invalidDeepLinks(String)

    public var description: String {
        switch self {
        case .unsupportedProtocol(let v):
            return "unsupported protocol version \(v) (expected \(kibannoProtocolVersion))"
        case .invalidJson(let msg):
            return "invalid manifest JSON: \(msg)"
        case .invalidAppId(let id):
            return "invalid app id '\(id)': must be reverse-DNS lowercase"
        case .invalidAppName:
            return "invalid app name: must be 1..64 non-blank characters"
        case .emptyOrigins:
            return "origins allowlist cannot be empty"
        case .invalidOrigin(let origin, let reason):
            return "invalid pinned origin '\(origin)': \(reason)"
        case .startUrlNotPinned(let u):
            return "start_url '\(u)' is not allowed by pinned origins"
        case .invalidTab(let id, let reason):
            return "invalid navigation tab '\(id)': \(reason)"
        case .invalidRoute(let pattern, let reason):
            return "invalid route rule '\(pattern)': \(reason)"
        case .invalidVaultAsset(let path, let reason):
            return "invalid vault asset '\(path)': \(reason)"
        case .vaultIntegrityMismatch(let path):
            return "vault integrity mismatch for '\(path)'"
        case .invalidDeepLinks(let msg):
            return "invalid deep link configuration: \(msg)"
        }
    }
}

public enum FormFactor: String, Codable, Sendable, Equatable, Hashable {
    case phone
    case tablet
    case desktop
}

public enum ColorScheme: String, Codable, Sendable, Equatable, Hashable {
    case system
    case light
    case dark
}

public enum Capability: String, Codable, Sendable, Equatable, Hashable {
    case navigation = "navigation"
    case haptics = "haptics"
    case biometrics = "biometrics"
    case keychain = "keychain"
    case push = "push"
    case share = "share"
    case clipboard = "clipboard"
    case qr = "qr"
    case device = "device"
    case network = "network"
    case desktopTray = "desktop.tray"
    case desktopWindow = "desktop.window"
    case desktopNotifications = "desktop.notifications"

    public var allowedActions: Set<String> {
        switch self {
        case .navigation:
            return ["push", "replace", "pop", "modal", "dismiss", "open_external", "select_tab", "set_title"]
        case .haptics:
            return ["impact", "selection", "notification"]
        case .biometrics:
            return ["is_available", "verify"]
        case .keychain:
            return ["get", "set", "delete"]
        case .push:
            return ["request_permission", "get_token", "set_badge"]
        case .share:
            return ["open"]
        case .clipboard:
            return ["write", "read"]
        case .qr:
            return ["scan"]
        case .device:
            return ["info"]
        case .network:
            return ["status"]
        case .desktopTray:
            return ["set_tooltip", "set_badge"]
        case .desktopWindow:
            return ["set_title", "open_window", "focus", "minimize", "toggle_fullscreen"]
        case .desktopNotifications:
            return ["notify"]
        }
    }
}

public enum PhoneChrome: String, Codable, Sendable, Equatable {
    case bottomTabs = "bottom_tabs"
    case stackOnly = "stack_only"
}

public enum TabletChrome: String, Codable, Sendable, Equatable {
    case rail = "rail"
    case splitView = "split_view"
    case bottomTabs = "bottom_tabs"
}

public enum DesktopChrome: String, Codable, Sendable, Equatable {
    case sidebar = "sidebar"
    case topTabs = "top_tabs"
    case minimal = "minimal"
}

public enum Presentation: String, Codable, Sendable, Equatable {
    case push
    case replace
    case detail
    case modal
    case sheet
    case window
    case external
    case native
}

public struct AppConfig: Codable, Sendable, Equatable {
    public let id: String
    public let name: String
    public let version: String
    public let startUrl: String
    public let themeColor: String?
    public let backgroundColor: String?
    public let icon: String?
    public let colorScheme: ColorScheme

    enum CodingKeys: String, CodingKey {
        case id, name, version, icon
        case startUrl = "start_url"
        case themeColor = "theme_color"
        case backgroundColor = "background_color"
        case colorScheme = "color_scheme"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        name = try c.decode(String.self, forKey: .name)
        version = try c.decodeIfPresent(String.self, forKey: .version) ?? "0.1.0"
        startUrl = try c.decode(String.self, forKey: .startUrl)
        themeColor = try c.decodeIfPresent(String.self, forKey: .themeColor)
        backgroundColor = try c.decodeIfPresent(String.self, forKey: .backgroundColor)
        icon = try c.decodeIfPresent(String.self, forKey: .icon)
        colorScheme = try c.decodeIfPresent(ColorScheme.self, forKey: .colorScheme) ?? .system
    }
}

public struct NavTab: Codable, Sendable, Equatable, Identifiable {
    public let id: String
    public let label: String
    public let path: String
    public let icon: String
    public let badgeEndpoint: String?

    enum CodingKeys: String, CodingKey {
        case id, label, path, icon
        case badgeEndpoint = "badge_endpoint"
    }
}

public struct NavigationConfig: Codable, Sendable, Equatable {
    public let phone: PhoneChrome
    public let tablet: TabletChrome
    public let desktop: DesktopChrome
    public let tabs: [NavTab]

    public init(
        phone: PhoneChrome = .bottomTabs,
        tablet: TabletChrome = .rail,
        desktop: DesktopChrome = .sidebar,
        tabs: [NavTab] = []
    ) {
        self.phone = phone
        self.tablet = tablet
        self.desktop = desktop
        self.tabs = tabs
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        phone = try c.decodeIfPresent(PhoneChrome.self, forKey: .phone) ?? .bottomTabs
        tablet = try c.decodeIfPresent(TabletChrome.self, forKey: .tablet) ?? .rail
        desktop = try c.decodeIfPresent(DesktopChrome.self, forKey: .desktop) ?? .sidebar
        tabs = try c.decodeIfPresent([NavTab].self, forKey: .tabs) ?? []
    }
}

public struct RouteRule: Codable, Sendable, Equatable {
    public let pattern: String
    public let host: String?
    public let phone: Presentation
    public let tablet: Presentation
    public let desktop: Presentation
    public let nativeScreen: String?
    public let title: String?
    public let pullToRefresh: Bool
    public let snapshotCache: Bool

    enum CodingKeys: String, CodingKey {
        case pattern, host, phone, tablet, desktop, title
        case nativeScreen = "native_screen"
        case pullToRefresh = "pull_to_refresh"
        case snapshotCache = "snapshot_cache"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        pattern = try c.decode(String.self, forKey: .pattern)
        host = try c.decodeIfPresent(String.self, forKey: .host)
        phone = try c.decodeIfPresent(Presentation.self, forKey: .phone) ?? .push
        tablet = try c.decodeIfPresent(Presentation.self, forKey: .tablet) ?? .push
        desktop = try c.decodeIfPresent(Presentation.self, forKey: .desktop) ?? .replace
        nativeScreen = try c.decodeIfPresent(String.self, forKey: .nativeScreen)
        title = try c.decodeIfPresent(String.self, forKey: .title)
        pullToRefresh = try c.decodeIfPresent(Bool.self, forKey: .pullToRefresh) ?? true
        snapshotCache = try c.decodeIfPresent(Bool.self, forKey: .snapshotCache) ?? true
    }

    public func presentation(for formFactor: FormFactor) -> Presentation {
        switch formFactor {
        case .phone: return phone
        case .tablet: return tablet
        case .desktop: return desktop
        }
    }
}

public struct VaultAsset: Codable, Sendable, Equatable {
    public let urlPath: String
    public let localFile: String
    public let sha384: String
    public let contentType: String

    enum CodingKeys: String, CodingKey {
        case urlPath = "url_path"
        case localFile = "local_file"
        case sha384
        case contentType = "content_type"
    }

    public init(urlPath: String, localFile: String, sha384: String, contentType: String) {
        self.urlPath = urlPath
        self.localFile = localFile
        self.sha384 = sha384
        self.contentType = contentType
    }
}

public struct VaultConfig: Codable, Sendable, Equatable {
    public let enabled: Bool
    public let assets: [VaultAsset]

    public init(enabled: Bool = true, assets: [VaultAsset] = []) {
        self.enabled = enabled
        self.assets = assets
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        assets = try c.decodeIfPresent([VaultAsset].self, forKey: .assets) ?? []
    }
}

public struct DeepLinksConfig: Codable, Sendable, Equatable {
    public let appleTeamId: String?
    public let androidSha256Fingerprints: [String]
    public let paths: [String]

    enum CodingKeys: String, CodingKey {
        case appleTeamId = "apple_team_id"
        case androidSha256Fingerprints = "android_sha256_fingerprints"
        case paths
    }

    public init(appleTeamId: String? = nil, androidSha256Fingerprints: [String] = [], paths: [String] = []) {
        self.appleTeamId = appleTeamId
        self.androidSha256Fingerprints = androidSha256Fingerprints
        self.paths = paths
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        appleTeamId = try c.decodeIfPresent(String.self, forKey: .appleTeamId)
        androidSha256Fingerprints = try c.decodeIfPresent([String].self, forKey: .androidSha256Fingerprints) ?? []
        paths = try c.decodeIfPresent([String].self, forKey: .paths) ?? []
    }
}

public enum SidecarMode: String, Codable, Sendable, Equatable {
    case localFrankenphp = "local_frankenphp"
    case localPhp = "local_php"
}

public struct SidecarConfig: Codable, Sendable, Equatable {
    public let mode: SidecarMode
    public let binary: String?
    public let docroot: String
    public let routerScript: String?
    public let port: Int
    public let healthPath: String

    enum CodingKeys: String, CodingKey {
        case mode, binary, docroot, port
        case routerScript = "router_script"
        case healthPath = "health_path"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        mode = try c.decode(SidecarMode.self, forKey: .mode)
        binary = try c.decodeIfPresent(String.self, forKey: .binary)
        docroot = try c.decode(String.self, forKey: .docroot)
        routerScript = try c.decodeIfPresent(String.self, forKey: .routerScript)
        port = try c.decodeIfPresent(Int.self, forKey: .port) ?? 0
        healthPath = try c.decodeIfPresent(String.self, forKey: .healthPath) ?? "/.well-known/kibanno.json"
    }
}

public struct DesktopConfig: Codable, Sendable, Equatable {
    public let width: Int
    public let height: Int
    public let minWidth: Int
    public let minHeight: Int
    public let tray: Bool
    public let singleInstance: Bool
    public let sidecar: SidecarConfig?

    enum CodingKeys: String, CodingKey {
        case width, height, tray, sidecar
        case minWidth = "min_width"
        case minHeight = "min_height"
        case singleInstance = "single_instance"
    }

    public init(
        width: Int = 1280,
        height: Int = 820,
        minWidth: Int = 760,
        minHeight: Int = 540,
        tray: Bool = false,
        singleInstance: Bool = true,
        sidecar: SidecarConfig? = nil
    ) {
        self.width = width
        self.height = height
        self.minWidth = minWidth
        self.minHeight = minHeight
        self.tray = tray
        self.singleInstance = singleInstance
        self.sidecar = sidecar
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        width = try c.decodeIfPresent(Int.self, forKey: .width) ?? 1280
        height = try c.decodeIfPresent(Int.self, forKey: .height) ?? 820
        minWidth = try c.decodeIfPresent(Int.self, forKey: .minWidth) ?? 760
        minHeight = try c.decodeIfPresent(Int.self, forKey: .minHeight) ?? 540
        tray = try c.decodeIfPresent(Bool.self, forKey: .tray) ?? false
        singleInstance = try c.decodeIfPresent(Bool.self, forKey: .singleInstance) ?? true
        sidecar = try c.decodeIfPresent(SidecarConfig.self, forKey: .sidecar)
    }
}

public struct KibannoManifest: Codable, Sendable, Equatable {
    public let protocolVersion: Int
    public let app: AppConfig
    public let origins: [String]
    public let capabilities: [Capability]
    public let navigation: NavigationConfig
    public let routes: [RouteRule]
    public let vault: VaultConfig
    public let deepLinks: DeepLinksConfig
    public let desktop: DesktopConfig

    enum CodingKeys: String, CodingKey {
        case protocolVersion = "protocol"
        case app, origins, capabilities, navigation, routes, vault, desktop
        case deepLinks = "deep_links"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        protocolVersion = try c.decode(Int.self, forKey: .protocolVersion)
        app = try c.decode(AppConfig.self, forKey: .app)
        origins = try c.decode([String].self, forKey: .origins)
        capabilities = try c.decode([Capability].self, forKey: .capabilities)
        navigation = try c.decodeIfPresent(NavigationConfig.self, forKey: .navigation) ?? NavigationConfig()
        routes = try c.decodeIfPresent([RouteRule].self, forKey: .routes) ?? []
        vault = try c.decodeIfPresent(VaultConfig.self, forKey: .vault) ?? VaultConfig()
        deepLinks = try c.decodeIfPresent(DeepLinksConfig.self, forKey: .deepLinks) ?? DeepLinksConfig()
        desktop = try c.decodeIfPresent(DesktopConfig.self, forKey: .desktop) ?? DesktopConfig()
    }

    public static func fromJSONString(_ raw: String) throws -> KibannoManifest {
        let clean = raw.hasPrefix("\u{FEFF}") ? String(raw.dropFirst()) : raw
        guard let data = clean.data(using: .utf8) else {
            throw ProtocolError.invalidJson("invalid UTF-8")
        }
        let manifest: KibannoManifest
        do {
            manifest = try JSONDecoder().decode(KibannoManifest.self, from: data)
        } catch {
            throw ProtocolError.invalidJson(error.localizedDescription)
        }
        try manifest.validate()
        return manifest
    }

    public func hasCapability(_ cap: Capability) -> Bool {
        capabilities.contains(cap)
    }

    public func resolvedStartURL() throws -> URL {
        let policy = try OriginPolicy.fromManifest(self)
        let trimmed = app.startUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        let resolved: URL
        if trimmed.hasPrefix("/") {
            guard let primary = policy.primaryURL, let joined = URL(string: trimmed, relativeTo: primary)?.absoluteURL else {
                throw ProtocolError.startUrlNotPinned(app.startUrl)
            }
            resolved = joined
        } else {
            guard let parsed = URL(string: trimmed) else {
                throw ProtocolError.startUrlNotPinned(app.startUrl)
            }
            resolved = parsed
        }
        guard policy.isAllowed(resolved) else {
            throw ProtocolError.startUrlNotPinned(app.startUrl)
        }
        return resolved
    }

    public func validate() throws {
        guard protocolVersion == kibannoProtocolVersion else {
            throw ProtocolError.unsupportedProtocol(protocolVersion)
        }
        guard matches(app.id, pattern: "^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$") else {
            throw ProtocolError.invalidAppId(app.id)
        }
        let trimmedName = app.name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedName.isEmpty, trimmedName.count <= 64 else {
            throw ProtocolError.invalidAppName
        }

        _ = try resolvedStartURL()
        try validateTabs()
        try validateRoutes()
        try validateVault()
        try validateDeepLinks()
    }

    private func validateTabs() throws {
        guard navigation.tabs.count <= 8 else {
            throw ProtocolError.invalidTab(id: "tabs", reason: "maximum of 8 navigation tabs allowed")
        }
        var seen = Set<String>()
        for tab in navigation.tabs {
            guard matches(tab.id, pattern: "^[a-z][a-z0-9_-]{0,31}$") else {
                throw ProtocolError.invalidTab(id: tab.id, reason: "invalid tab id")
            }
            guard seen.insert(tab.id).inserted else {
                throw ProtocolError.invalidTab(id: tab.id, reason: "duplicate tab id")
            }
            let lbl = tab.label.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !lbl.isEmpty, lbl.count <= 24 else {
                throw ProtocolError.invalidTab(id: tab.id, reason: "label must be 1..24 characters")
            }
            guard tab.path.hasPrefix("/") else {
                throw ProtocolError.invalidTab(id: tab.id, reason: "path must start with '/'")
            }
        }
    }

    private func validateRoutes() throws {
        for route in routes {
            guard route.pattern.hasPrefix("/") else {
                throw ProtocolError.invalidRoute(pattern: route.pattern, reason: "pattern must start with '/'")
            }
            let usesNative = route.phone == .native || route.tablet == .native || route.desktop == .native
            if usesNative {
                guard let screen = route.nativeScreen, matches(screen, pattern: "^[A-Za-z][A-Za-z0-9_]{1,63}$") else {
                    throw ProtocolError.invalidRoute(pattern: route.pattern, reason: "native presentation requires a valid native_screen")
                }
            }
            if route.phone == .detail || route.phone == .window {
                throw ProtocolError.invalidRoute(pattern: route.pattern, reason: "phone cannot use detail or window")
            }
            if route.tablet == .window {
                throw ProtocolError.invalidRoute(pattern: route.pattern, reason: "tablet cannot use window")
            }
            if route.desktop == .sheet {
                throw ProtocolError.invalidRoute(pattern: route.pattern, reason: "desktop cannot use sheet")
            }
        }
    }

    private func validateVault() throws {
        var seen = Set<String>()
        for asset in vault.assets {
            guard asset.urlPath.hasPrefix("/"), !asset.urlPath.contains("..") else {
                throw ProtocolError.invalidVaultAsset(urlPath: asset.urlPath, reason: "invalid url_path")
            }
            guard seen.insert(asset.urlPath).inserted else {
                throw ProtocolError.invalidVaultAsset(urlPath: asset.urlPath, reason: "duplicate url_path")
            }
            guard !asset.localFile.trimmingCharacters(in: .whitespaces).isEmpty,
                  !asset.localFile.contains(".."),
                  !asset.localFile.hasPrefix("/"),
                  !asset.localFile.hasPrefix("\\")
            else {
                throw ProtocolError.invalidVaultAsset(urlPath: asset.urlPath, reason: "local_file must be relative without '..'")
            }
            guard matches(asset.sha384, pattern: "^sha384-[A-Za-z0-9+/=]{64}$") else {
                throw ProtocolError.invalidVaultAsset(urlPath: asset.urlPath, reason: "invalid SHA-384 SRI")
            }
        }
    }

    private func validateDeepLinks() throws {
        if let team = deepLinks.appleTeamId {
            guard matches(team, pattern: "^[A-Z0-9]{10}$") else {
                throw ProtocolError.invalidDeepLinks("apple_team_id must be 10 uppercase alphanumeric characters")
            }
        }
        for fp in deepLinks.androidSha256Fingerprints {
            guard matches(fp, pattern: "^([0-9A-Fa-f]{2}:){31}[0-9A-Fa-f]{2}$") else {
                throw ProtocolError.invalidDeepLinks("invalid Android SHA-256 fingerprint '\(fp)'")
            }
        }
    }
}

internal func matches(_ value: String, pattern: String) -> Bool {
    guard let re = try? NSRegularExpression(pattern: pattern) else { return false }
    let range = NSRange(value.startIndex..<value.endIndex, in: value)
    return re.firstMatch(in: value, range: range) != nil
}
