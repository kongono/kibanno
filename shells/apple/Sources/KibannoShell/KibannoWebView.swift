#if os(iOS)
import Foundation
import KibannoProtocol
import SwiftUI
import WebKit

/// Zero-flash, zero-trust `WKWebView` host for iPhone & iPadOS.
public struct KibannoWebView: UIViewRepresentable {
    public let url: URL
    public let formFactor: FormFactor
    public let bridge: AppleBridgeController
    public let origins: OriginPolicy
    public let resolver: RouteResolver
    public let vault: AssetVault
    public let reloadToken: Int
    public let onRouteIntercepted: @MainActor (URL, ResolvedRoute) -> Bool
    public let onTitleChanged: @MainActor (String) -> Void
    public let onLoadingChanged: @MainActor (Bool) -> Void
    public let onOfflineError: @MainActor (Bool) -> Void

    public init(
        url: URL,
        formFactor: FormFactor,
        bridge: AppleBridgeController,
        origins: OriginPolicy,
        resolver: RouteResolver,
        vault: AssetVault,
        reloadToken: Int,
        onRouteIntercepted: @escaping @MainActor (URL, ResolvedRoute) -> Bool,
        onTitleChanged: @escaping @MainActor (String) -> Void,
        onLoadingChanged: @escaping @MainActor (Bool) -> Void,
        onOfflineError: @escaping @MainActor (Bool) -> Void
    ) {
        self.url = url
        self.formFactor = formFactor
        self.bridge = bridge
        self.origins = origins
        self.resolver = resolver
        self.vault = vault
        self.reloadToken = reloadToken
        self.onRouteIntercepted = onRouteIntercepted
        self.onTitleChanged = onTitleChanged
        self.onLoadingChanged = onLoadingChanged
        self.onOfflineError = onOfflineError
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    public func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.setURLSchemeHandler(VaultSchemeHandler(vault: vault), forURLScheme: "kibanno-vault")

        let contentController = WKUserContentController()
        let script = WKUserScript(
            source: bridge.buildEnvInjectionScript(formFactor: formFactor),
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        )
        contentController.addUserScript(script)
        contentController.add(bridge, name: "kibanno")
        config.userContentController = contentController

        let webView = WKWebView(frame: .zero, configuration: config)
        webView.navigationDelegate = context.coordinator
        webView.allowsBackForwardNavigationGestures = true
        webView.isOpaque = false
        webView.backgroundColor = UIColor(red: 0.043, green: 0.063, blue: 0.125, alpha: 1.0)
        webView.scrollView.backgroundColor = webView.backgroundColor

        let refresh = UIRefreshControl()
        refresh.addTarget(context.coordinator, action: #selector(Coordinator.handlePullToRefresh(_:)), for: .valueChanged)
        webView.scrollView.refreshControl = refresh

        context.coordinator.load(url: url, reloadToken: reloadToken, in: webView)
        return webView
    }

    public func updateUIView(_ webView: WKWebView, context: Context) {
        context.coordinator.parent = self
        context.coordinator.load(url: url, reloadToken: reloadToken, in: webView)
    }

    @MainActor
    public final class Coordinator: NSObject, WKNavigationDelegate {
        var parent: KibannoWebView
        private var lastLoadedKey: String?

        init(parent: KibannoWebView) {
            self.parent = parent
        }

        func load(url: URL, reloadToken: Int, in webView: WKWebView) {
            let key = "\(url.absoluteString)#\(reloadToken)"
            guard lastLoadedKey != key else { return }
            lastLoadedKey = key
            guard parent.origins.isAllowed(url) else { return }

            var req = URLRequest(url: url)
            req.setValue("ios", forHTTPHeaderField: "X-Kibanno-Platform")
            req.setValue(parent.formFactor == .tablet ? "tablet" : "phone", forHTTPHeaderField: "X-Kibanno-Form-Factor")
            req.setValue("native", forHTTPHeaderField: "X-Kibanno-Chrome")
            webView.load(req)
        }

        @objc func handlePullToRefresh(_ sender: UIRefreshControl) {
            if let webView = sender.superview?.superview as? WKWebView {
                webView.reload()
            }
            sender.endRefreshing()
        }

        public func webView(
            _ webView: WKWebView,
            decidePolicyFor navigationAction: WKNavigationAction
        ) async -> WKNavigationActionPolicy {
            guard navigationAction.targetFrame?.isMainFrame ?? true,
                  let target = navigationAction.request.url
            else {
                return .allow
            }

            let resolved = parent.resolver.resolve(target, formFactor: parent.formFactor)
            if resolved.presentation == .external {
                parent.bridge.openExternalURL(target)
                return .cancel
            }

            if navigationAction.navigationType == .linkActivated {
                let intercepted = parent.onRouteIntercepted(target, resolved)
                return intercepted ? .cancel : .allow
            }
            return .allow
        }

        public func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
            parent.onOfflineError(false)
            parent.onLoadingChanged(true)
        }

        public func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            parent.onLoadingChanged(false)
            if let title = webView.title, !title.isEmpty {
                parent.onTitleChanged(title)
            }
        }

        public func webView(
            _ webView: WKWebView,
            didFailProvisionalNavigation navigation: WKNavigation!,
            withError error: any Error
        ) {
            parent.onLoadingChanged(false)
            let nsErr = error as NSError
            if nsErr.code != NSURLErrorCancelled {
                parent.onOfflineError(true)
            }
        }
    }
}
#endif
