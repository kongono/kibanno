#if os(iOS)
import Foundation
import KibannoProtocol
import SwiftUI

private struct ModalPresentationItem: Identifiable {
    let id = UUID()
    let url: URL
    let title: String
}

/// Adaptive SwiftUI shell for iPhone & iPadOS:
///  - iPhone (`.compact`): native `TabView` bottom tabs + `NavigationStack` + native `.sheet`.
///  - iPadOS (`.regular`): native `NavigationSplitView` sidebar + primary content + detail split pane.
///  - Universal Links (`.onOpenURL`), `NWPathMonitor` offline banner, and pure-native SwiftUI escape hatch.
public struct KibannoShellView: View {
    private let manifest: KibannoManifest
    private let origins: OriginPolicy
    private let resolver: RouteResolver
    private let vault: AssetVault
    private let bridge: AppleBridgeController
    private let nativeScreens: NativeScreenRegistry

    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var network = NetworkMonitor()
    @State private var selectedTabId: String
    @State private var primaryURL: URL
    @State private var detailURL: URL?
    @State private var detailTitle: String = "Detail"
    @State private var modalItem: ModalPresentationItem?
    @State private var nativeScreenName: String?
    @State private var currentTitle: String
    @State private var isLoading: Bool = false
    @State private var hasOfflineError: Bool = false
    @State private var reloadToken: Int = 0
    @State private var backStack: [URL] = []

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
        _selectedTabId = State(initialValue: manifest.navigation.tabs.first?.id ?? "home")
        _primaryURL = State(initialValue: start)
        _currentTitle = State(initialValue: manifest.app.name)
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
        .sheet(item: $modalItem) { item in
            NavigationStack {
                KibannoWebView(
                    url: item.url,
                    formFactor: formFactor,
                    bridge: bridge,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    reloadToken: reloadToken,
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
                _ = handleIntercept(url: incoming, resolved: resolved)
            }
        }
    }

    private var iPhoneTabLayout: some View {
        TabView(selection: $selectedTabId) {
            ForEach(manifest.navigation.tabs) { tab in
                NavigationStack {
                    primaryContent
                        .navigationTitle(currentTitle)
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar {
                            if !backStack.isEmpty || nativeScreenName != nil {
                                ToolbarItem(placement: .topBarLeading) {
                                    Button {
                                        if nativeScreenName != nil {
                                            nativeScreenName = nil
                                        } else if let prev = backStack.popLast() {
                                            primaryURL = prev
                                        }
                                    } label: {
                                        Label("Back", systemImage: "chevron.left")
                                    }
                                }
                            }
                            ToolbarItem(placement: .topBarTrailing) {
                                Button { reloadToken += 1 } label: {
                                    Image(systemName: "arrow.clockwise")
                                }
                            }
                        }
                }
                .tabItem {
                    Label(tab.label, systemImage: sfSymbol(for: tab.icon))
                }
                .tag(tab.id)
            }
        }
        .onChange(of: selectedTabId) { _, newId in
            if let tab = manifest.navigation.tabs.first(where: { $0.id == newId }),
               let start = try? manifest.resolvedStartURL(),
               let dest = URL(string: tab.path, relativeTo: start)?.absoluteURL
            {
                backStack.removeAll()
                nativeScreenName = nil
                primaryURL = dest
                currentTitle = tab.label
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
                    reloadToken: reloadToken,
                    onRouteIntercepted: { url, resolved in handleIntercept(url: url, resolved: resolved) },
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
        .onChange(of: selectedTabId) { _, newId in
            if let tab = manifest.navigation.tabs.first(where: { $0.id == newId }),
               let start = try? manifest.resolvedStartURL(),
               let dest = URL(string: tab.path, relativeTo: start)?.absoluteURL
            {
                nativeScreenName = nil
                detailURL = nil
                primaryURL = dest
                currentTitle = tab.label
            }
        }
    }

    @ViewBuilder
    private var primaryContent: some View {
        VStack(spacing: 0) {
            if !network.isOnline {
                HStack {
                    Image(systemName: "wifi.slash")
                    Text("Offline — reconnecting automatically")
                        .font(.footnote)
                    Spacer()
                    Button("Retry") { reloadToken += 1 }
                        .font(.footnote.bold())
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(Color.red.opacity(0.85))
                .foregroundStyle(.white)
            }

            if let screen = nativeScreenName {
                nativeScreens.view(
                    for: NativeScreenContext(
                        screenName: screen,
                        routeURL: primaryURL,
                        origins: origins,
                        onNavigate: { target in
                            nativeScreenName = nil
                            primaryURL = target
                        },
                        onClose: { nativeScreenName = nil }
                    )
                )
            } else if hasOfflineError {
                ContentUnavailableView {
                    Label("Cannot Reach Server", systemImage: "wifi.exclamationmark")
                } description: {
                    Text("Check your connection and try again.")
                } actions: {
                    Button("Try Again") {
                        hasOfflineError = false
                        reloadToken += 1
                    }
                    .buttonStyle(.borderedProminent)
                }
            } else {
                KibannoWebView(
                    url: primaryURL,
                    formFactor: formFactor,
                    bridge: bridge,
                    origins: origins,
                    resolver: resolver,
                    vault: vault,
                    reloadToken: reloadToken,
                    onRouteIntercepted: { url, resolved in handleIntercept(url: url, resolved: resolved) },
                    onTitleChanged: { currentTitle = $0 },
                    onLoadingChanged: { isLoading = $0 },
                    onOfflineError: { hasOfflineError = $0 }
                )
            }
        }
    }

    private func handleIntercept(url: URL, resolved: ResolvedRoute) -> Bool {
        switch resolved.presentation {
        case .native:
            nativeScreenName = resolved.nativeScreen ?? "NativeScreen"
            if let t = resolved.title { currentTitle = t }
            return true
        case .sheet, .modal:
            modalItem = ModalPresentationItem(url: url, title: resolved.title ?? manifest.app.name)
            return true
        case .detail:
            if formFactor == .tablet {
                detailURL = url
                detailTitle = resolved.title ?? "Detail"
                return true
            }
            backStack.append(primaryURL)
            primaryURL = url
            if let t = resolved.title { currentTitle = t }
            return true
        case .push:
            if url != primaryURL {
                backStack.append(primaryURL)
                primaryURL = url
                if let t = resolved.title { currentTitle = t }
                return true
            }
            return false
        case .replace:
            primaryURL = url
            if let t = resolved.title { currentTitle = t }
            return true
        case .window, .external:
            return false
        }
    }

    private var iPadContentColumn: some View {
        primaryContent
            .navigationTitle(currentTitle)
            .toolbar {
                Button {
                    reloadToken += 1
                } label: {
                    Image(systemName: "arrow.clockwise")
                }
            }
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
