#if os(iOS)
import Foundation
import KibannoProtocol
import Observation
import SwiftUI

private struct ModalPresentationItem: Identifiable {
    let id = UUID()
    let url: URL
    let title: String
}

@MainActor
@Observable
private final class ShellBridgeCoordinator: AppleBridgeNavigationDelegate {
    var formFactor: FormFactor = .phone
    var online: Bool = true
    var dismissCounter: Int = 0
    var requestedTitle: String?
    var navRequestSeq: Int = 0
    var navRequestURL: URL?

    private let baseURL: URL
    private let origins: OriginPolicy

    init(baseURL: URL, origins: OriginPolicy) {
        self.baseURL = baseURL
        self.origins = origins
    }

    func bridgeDidRequestNavigate(action: String, url: String) {
        guard let resolved = URL(string: url, relativeTo: baseURL)?.absoluteURL,
              origins.isAllowed(resolved)
        else { return }
        navRequestURL = resolved
        navRequestSeq += 1
    }

    func bridgeDidRequestTitle(_ title: String) {
        requestedTitle = title
    }

    func bridgeDidRequestDismissModal() {
        dismissCounter += 1
    }

    func currentFormFactor() -> FormFactor { formFactor }
    func isOnline() -> Bool { online }
}

/// Independent per-tab pane keeping its own `WKWebView`, URL, back stack & scroll position warm at 0 ms.
private struct KibannoTabPane: View {
    let tab: NavTab
    let initialURL: URL
    let formFactor: FormFactor
    let manifest: KibannoManifest
    let origins: OriginPolicy
    let resolver: RouteResolver
    let vault: AssetVault
    let bridge: AppleBridgeController
    let nativeScreens: NativeScreenRegistry
    let isOnline: Bool
    let globalReloadToken: Int
    let onOpenModal: @MainActor (URL, String) -> Void
    let onOpenDetail: @MainActor (URL, String) -> Void

    @State private var currentURL: URL
    @State private var backStack: [URL] = []
    @State private var title: String
    @State private var nativeScreenName: String?
    @State private var hasOfflineError: Bool = false
    @State private var localReloadToken: Int = 0

    init(
        tab: NavTab,
        initialURL: URL,
        formFactor: FormFactor,
        manifest: KibannoManifest,
        origins: OriginPolicy,
        resolver: RouteResolver,
        vault: AssetVault,
        bridge: AppleBridgeController,
        nativeScreens: NativeScreenRegistry,
        isOnline: Bool,
        globalReloadToken: Int,
        onOpenModal: @escaping @MainActor (URL, String) -> Void,
        onOpenDetail: @escaping @MainActor (URL, String) -> Void
    ) {
        self.tab = tab
        self.initialURL = initialURL
        self.formFactor = formFactor
        self.manifest = manifest
        self.origins = origins
        self.resolver = resolver
        self.vault = vault
        self.bridge = bridge
        self.nativeScreens = nativeScreens
        self.isOnline = isOnline
        self.globalReloadToken = globalReloadToken
        self.onOpenModal = onOpenModal
        self.onOpenDetail = onOpenDetail
        _currentURL = State(initialValue: initialURL)
        _title = State(initialValue: tab.label)
    }

    var body: some View {
        VStack(spacing: 0) {
            if !isOnline {
                HStack {
                    Image(systemName: "wifi.slash")
                    Text("Offline — reconnecting automatically")
                        .font(.footnote)
                    Spacer()
                    Button("Retry") { localReloadToken += 1 }
                        .font(.footnote.bold())
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(Color.red.opacity(0.85))
                .foregroundStyle(.white)
            }

            ZStack {
                KibannoWebView(
                    url: currentURL,
                    formFactor: formFactor,
                    bridge: bridge,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    reloadToken: localReloadToken + globalReloadToken,
                    onRouteIntercepted: { url, resolved in handleIntercept(url: url, resolved: resolved) },
                    onTitleChanged: { title = $0 },
                    onLoadingChanged: { _ in },
                    onOfflineError: { hasOfflineError = $0 }
                )

                if let screen = nativeScreenName {
                    nativeScreens.view(
                        for: NativeScreenContext(
                            screenName: screen,
                            routeURL: currentURL,
                            origins: origins,
                            onNavigate: { target in
                                nativeScreenName = nil
                                currentURL = target
                            },
                            onClose: { nativeScreenName = nil }
                        )
                    )
                    .background(Color(uiColor: .systemBackground))
                } else if hasOfflineError {
                    ContentUnavailableView {
                        Label("Cannot Reach Server", systemImage: "wifi.exclamationmark")
                    } description: {
                        Text("Check your connection and try again.")
                    } actions: {
                        Button("Try Again") {
                            hasOfflineError = false
                            localReloadToken += 1
                        }
                        .buttonStyle(.borderedProminent)
                    }
                    .background(Color(uiColor: .systemBackground))
                }
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if !backStack.isEmpty || nativeScreenName != nil {
                ToolbarItem(placement: .topBarLeading) {
                    Button {
                        if nativeScreenName != nil {
                            nativeScreenName = nil
                        } else if let prev = backStack.popLast() {
                            currentURL = prev
                        }
                    } label: {
                        Label("Back", systemImage: "chevron.left")
                    }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Button { localReloadToken += 1 } label: {
                    Image(systemName: "arrow.clockwise")
                }
            }
        }
    }

    private func handleIntercept(url: URL, resolved: ResolvedRoute) -> Bool {
        switch resolved.presentation {
        case .native:
            nativeScreenName = resolved.nativeScreen ?? "NativeScreen"
            if let t = resolved.title { title = t }
            return true
        case .sheet, .modal:
            onOpenModal(url, resolved.title ?? manifest.app.name)
            return true
        case .detail:
            if formFactor == .tablet {
                onOpenDetail(url, resolved.title ?? "Detail")
                return true
            }
            backStack.append(currentURL)
            currentURL = url
            if let t = resolved.title { title = t }
            return true
        case .push:
            if url != currentURL {
                backStack.append(currentURL)
                currentURL = url
                if let t = resolved.title { title = t }
                return true
            }
            return false
        case .replace:
            currentURL = url
            if let t = resolved.title { title = t }
            return true
        case .window, .external:
            return false
        }
    }
}

/// Adaptive SwiftUI shell for iPhone & iPadOS with 0 ms per-tab persistent `WKWebView` pool:
///  - iPhone (`.compact`): native `TabView` keeping each tab's `WKWebView` alive + `.sheet` dismiss refresh.
///  - iPadOS (`.regular`): native `NavigationSplitView` sidebar + warm per-tab content + detail split pane.
public struct KibannoShellView: View {
    private let manifest: KibannoManifest
    private let origins: OriginPolicy
    private let resolver: RouteResolver
    private let vault: AssetVault
    private let bridge: AppleBridgeController
    private let nativeScreens: NativeScreenRegistry
    private let startURL: URL

    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var network = NetworkMonitor()
    @State private var coordinator: ShellBridgeCoordinator
    @State private var selectedTabId: String
    @State private var detailURL: URL?
    @State private var detailTitle: String = "Detail"
    @State private var modalItem: ModalPresentationItem?
    @State private var globalReloadToken: Int = 0

    public init(
        manifest: KibannoManifest,
        origins: OriginPolicy,
        resolver: RouteResolver,
        vault: AssetVault,
        bridge: AppleBridgeController,
        nativeScreens: NativeScreenRegistry? = nil
    ) throws {
        self.manifest = manifest
        self.origins = origins
        self.resolver = resolver
        self.vault = vault
        self.bridge = bridge
        self.nativeScreens = nativeScreens ?? NativeScreenRegistry()
        let start = try manifest.resolvedStartURL()
        self.startURL = start
        let coord = ShellBridgeCoordinator(baseURL: start, origins: origins)
        bridge.navigationDelegate = coord
        _coordinator = State(initialValue: coord)
        _selectedTabId = State(initialValue: manifest.navigation.tabs.first?.id ?? "home")
    }

    private var formFactor: FormFactor {
        sizeClass == .regular ? .tablet : .phone
    }

    public var body: some View {
        Group {
            if formFactor == .tablet {
                iPadSplitLayout
            } else {
                iPhoneTabLayout
            }
        }
        .preferredColorScheme(preferredScheme)
        .onAppear {
            coordinator.formFactor = formFactor
            coordinator.online = network.isOnline
        }
        .onChange(of: sizeClass) { _, _ in
            coordinator.formFactor = formFactor
        }
        .onChange(of: network.isOnline) { _, isNowOnline in
            coordinator.online = isNowOnline
        }
        .onChange(of: coordinator.dismissCounter) { _, _ in
            modalItem = nil
            globalReloadToken += 1
        }
        .sheet(item: $modalItem) { item in
            NavigationStack {
                KibannoWebView(
                    url: item.url,
                    formFactor: formFactor,
                    bridge: bridge,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    reloadToken: 0,
                    onRouteIntercepted: { _, _ in false },
                    onTitleChanged: { _ in },
                    onLoadingChanged: { _ in },
                    onOfflineError: { _ in }
                )
                .navigationTitle(item.title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Done") { modalItem = nil }
                    }
                }
            }
        }
        .onOpenURL { incoming in
            if origins.isAllowed(incoming) {
                let resolved = resolver.resolve(incoming, formFactor: formFactor)
                if resolved.presentation == .sheet || resolved.presentation == .modal {
                    modalItem = ModalPresentationItem(url: incoming, title: resolved.title ?? manifest.app.name)
                } else if formFactor == .tablet && resolved.presentation == .detail {
                    detailURL = incoming
                    detailTitle = resolved.title ?? "Detail"
                }
            }
        }
    }

    private var iPhoneTabLayout: some View {
        TabView(selection: $selectedTabId) {
            ForEach(manifest.navigation.tabs) { tab in
                NavigationStack {
                    KibannoTabPane(
                        tab: tab,
                        initialURL: tabURL(for: tab),
                        formFactor: .phone,
                        manifest: manifest,
                        origins: origins,
                        resolver: resolver,
                        vault: vault,
                        bridge: bridge,
                        nativeScreens: nativeScreens,
                        isOnline: network.isOnline,
                        globalReloadToken: globalReloadToken,
                        onOpenModal: { url, title in modalItem = ModalPresentationItem(url: url, title: title) },
                        onOpenDetail: { _, _ in }
                    )
                }
                .tabItem {
                    Label(tab.label, systemImage: sfSymbol(for: tab.icon))
                }
                .tag(tab.id)
            }
        }
    }

    private var iPadSplitLayout: some View {
        NavigationSplitView {
            List(
                manifest.navigation.tabs,
                selection: Binding<String?>(
                    get: { selectedTabId },
                    set: { if let id = $0 { selectedTabId = id } }
                )
            ) { tab in
                Label(tab.label, systemImage: sfSymbol(for: tab.icon))
                    .tag(tab.id)
            }
            .navigationTitle(manifest.app.name)
        } content: {
            iPadContentColumn
        } detail: {
            if let dURL = detailURL {
                KibannoWebView(
                    url: dURL,
                    formFactor: .tablet,
                    bridge: bridge,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    reloadToken: globalReloadToken,
                    onRouteIntercepted: { url, resolved in
                        if resolved.presentation == .sheet || resolved.presentation == .modal {
                            modalItem = ModalPresentationItem(url: url, title: resolved.title ?? manifest.app.name)
                            return true
                        }
                        return false
                    },
                    onTitleChanged: { detailTitle = $0 },
                    onLoadingChanged: { _ in },
                    onOfflineError: { _ in }
                )
                .navigationTitle(detailTitle)
            } else {
                ContentUnavailableView(
                    manifest.app.name,
                    systemImage: "sidebar.right",
                    description: Text("Select an item to inspect in split view.")
                )
            }
        }
    }

    private var iPadContentColumn: some View {
        ZStack {
            ForEach(manifest.navigation.tabs) { tab in
                KibannoTabPane(
                    tab: tab,
                    initialURL: tabURL(for: tab),
                    formFactor: .tablet,
                    manifest: manifest,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    bridge: bridge,
                    nativeScreens: nativeScreens,
                    isOnline: network.isOnline,
                    globalReloadToken: globalReloadToken,
                    onOpenModal: { url, title in modalItem = ModalPresentationItem(url: url, title: title) },
                    onOpenDetail: { url, title in
                        detailURL = url
                        detailTitle = title
                    }
                )
                .opacity(selectedTabId == tab.id ? 1 : 0)
                .allowsHitTesting(selectedTabId == tab.id)
            }
        }
    }

    private func tabURL(for tab: NavTab) -> URL {
        URL(string: tab.path, relativeTo: startURL)?.absoluteURL ?? startURL
    }

    private var preferredScheme: SwiftUI.ColorScheme? {
        switch manifest.app.colorScheme {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    private func sfSymbol(for name: String) -> String {
        switch name.lowercased() {
        case "gavel", "auctions": return "hammer.fill"
        case "bookmark", "watchlist": return "bookmark.fill"
        case "bell", "activity": return "bell.fill"
        case "user", "account": return "person.crop.circle"
        case "settings": return "gearshape.fill"
        case "home": return "house.fill"
        default: return "safari.fill"
        }
    }
}
#endif
