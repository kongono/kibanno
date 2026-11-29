import Foundation
import KibannoProtocol
import LocalAuthentication
import Security
import WebKit

#if os(iOS)
import SafariServices
import UIKit
import UserNotifications
#endif

@MainActor
public protocol AppleBridgeNavigationDelegate: AnyObject {
    func bridgeDidRequestNavigate(action: String, url: String)
    func bridgeDidRequestTitle(_ title: String)
    func bridgeDidRequestDismissModal()
    func currentFormFactor() -> FormFactor
    func isOnline() -> Bool
}

/// Zero-trust Swift 6 `WKScriptMessageHandler` implementing Kibanno Bridge ABI v1.
///
/// Security guarantees:
/// 1. Reads authoritative `webView.url` directly on `@MainActor` (cannot be forged by page JS).
/// 2. Enforces pinned origins, constant-time 256-bit CSPRNG session nonce, declared capability ACL,
///    and typed action allowlist via `BridgeGuard`.
/// 3. Only evaluates response callbacks while the `WKWebView` remains on a pinned origin.
@MainActor
public final class AppleBridgeController: NSObject, WKScriptMessageHandler {
    public let manifest: KibannoManifest
    public let origins: OriginPolicy
    public let vault: AssetVault
    public let sessionNonce: String

    private let guardGate: BridgeGuard
    private let keychain: KeychainVault
    public weak var navigationDelegate: (any AppleBridgeNavigationDelegate)?

    public init(manifest: KibannoManifest, origins: OriginPolicy, vault: AssetVault) throws {
        self.manifest = manifest
        self.origins = origins
        self.vault = vault
        self.sessionNonce = Self.generateSessionNonce()
        self.guardGate = try BridgeGuard.fromManifest(manifest, sessionNonce: self.sessionNonce)
        self.keychain = KeychainVault(appId: manifest.app.id)
        super.init()
    }

    public func buildEnvInjectionScript(formFactor: FormFactor) -> String {
        let allowed = manifest.origins.map { "\"\(Self.escapeJS($0))\"" }.joined(separator: ",")
        let caps = manifest.capabilities.map { "\"\(Self.escapeJS($0.rawValue))\"" }.joined(separator: ",")
        let ff = (formFactor == .tablet) ? "tablet" : "phone"
        return """
        (function(){
          "use strict";
          var allowed = [\(allowed)];
          if (allowed.indexOf(window.location.origin) === -1) return;
          window.__KIBANNO_ENV__ = Object.freeze({
            platform: "ios",
            formFactor: "\(ff)",
            chrome: "native",
            nonce: "\(Self.escapeJS(sessionNonce))",
            capabilities: Object.freeze([\(caps)])
          });
          var root = document.documentElement;
          if (root) {
            root.dataset.kibannoPlatform = "ios";
            root.dataset.kibannoFormFactor = "\(ff)";
            root.dataset.kibannoChrome = "native";
          }
        })();
        """
    }

    public func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage
    ) {
        guard let webView = message.webView else { return }
        guard let bodyData = try? JSONSerialization.data(withJSONObject: message.body),
              let request = try? JSONDecoder().decode(BridgeRequest.self, from: bodyData)
        else {
            return
        }

        let callerURL = webView.url?.absoluteString
        if let denied = guardGate.authorize(callerURL: callerURL, request: request) {
            deliver(denied, to: webView)
            return
        }

        dispatchAuthorized(request, webView: webView)
    }

    public func openExternalURL(_ url: URL) {
        guard let scheme = url.scheme?.lowercased(), scheme == "https" || scheme == "http" else {
            return
        }
        #if os(iOS)
        guard let rootVC = Self.topViewController() else { return }
        let safari = SFSafariViewController(url: url)
        rootVC.present(safari, animated: true)
        #endif
    }

    private func dispatchAuthorized(_ req: BridgeRequest, webView: WKWebView) {
        switch req.capability {
        case .device:
            let ff = (navigationDelegate?.currentFormFactor() == .tablet) ? "tablet" : "phone"
            #if os(iOS)
            let model = UIDevice.current.model
            let sysVer = UIDevice.current.systemVersion
            #else
            let model = "Apple"
            let sysVer = ProcessInfo.processInfo.operatingSystemVersionString
            #endif
            deliver(
                .ok(
                    id: req.id,
                    data: .object([
                        "platform": .string("ios"),
                        "model": .string(model),
                        "system_version": .string(sysVer),
                        "form_factor": .string(ff),
                        "chrome": .string("native"),
                        "app_id": .string(manifest.app.id),
                        "app_name": .string(manifest.app.name),
                        "app_version": .string(manifest.app.version),
                        "vault_assets": .number(Double(vault.count)),
                    ])
                ),
                to: webView
            )

        case .network:
            let online = navigationDelegate?.isOnline() ?? true
            deliver(.ok(id: req.id, data: .object(["online": .bool(online)])), to: webView)

        case .haptics:
            handleHaptics(req, webView: webView)

        case .keychain:
            handleKeychain(req, webView: webView)

        case .biometrics:
            handleBiometrics(req, webView: webView)

        case .share:
            handleShare(req, webView: webView)

        case .clipboard:
            handleClipboard(req, webView: webView)

        case .push:
            handlePush(req, webView: webView)

        case .navigation:
            handleNavigation(req, webView: webView)

        case .qr:
            navigationDelegate?.bridgeDidRequestNavigate(action: "native_qr", url: "/scan-login")
            deliver(.ok(id: req.id, data: .object(["opened": .bool(true)])), to: webView)

        case .desktopTray, .desktopWindow, .desktopNotifications:
            deliver(
                .err(
                    id: req.id,
                    code: .unavailable,
                    message: "capability '\(req.capability.rawValue)' is unavailable on this shell"
                ),
                to: webView
            )
        }
    }

    private func handleHaptics(_ req: BridgeRequest, webView: WKWebView) {
        #if os(iOS)
        let style = req.payload["style"]?.stringValue ?? "light"
        switch req.action {
        case "selection":
            UISelectionFeedbackGenerator().selectionChanged()
        case "notification":
            let gen = UINotificationFeedbackGenerator()
            gen.notificationOccurred(style == "error" ? .error : (style == "warning" ? .warning : .success))
        default:
            let impact: UIImpactFeedbackGenerator.FeedbackStyle = switch style {
            case "heavy": .heavy
            case "medium": .medium
            default: .light
            }
            UIImpactFeedbackGenerator(style: impact).impactOccurred()
        }
        deliver(.ok(id: req.id, data: .object(["triggered": .bool(true)])), to: webView)
        #else
        deliver(.ok(id: req.id, data: .object(["supported": .bool(false)])), to: webView)
        #endif
    }

    private func handleClipboard(_ req: BridgeRequest, webView: WKWebView) {
        #if os(iOS)
        switch req.action {
        case "write":
            guard let text = req.payload["text"]?.stringValue, text.count <= 65_536 else {
                deliver(.err(id: req.id, code: .invalidPayload, message: "missing or oversized 'text'"), to: webView)
                return
            }
            UIPasteboard.general.string = text
            deliver(.ok(id: req.id, data: .object(["copied": .bool(true)])), to: webView)
        case "read":
            let text = UIPasteboard.general.string ?? ""
            deliver(.ok(id: req.id, data: .object(["text": .string(text)])), to: webView)
        default:
            deliver(.err(id: req.id, code: .unknownAction, message: "unknown clipboard action"), to: webView)
        }
        #else
        deliver(.err(id: req.id, code: .unavailable, message: "clipboard unavailable"), to: webView)
        #endif
    }

    private func handlePush(_ req: BridgeRequest, webView: WKWebView) {
        #if os(iOS)
        let reqId = req.id
        switch req.action {
        case "request_permission":
            Task { [weak self, weak webView] in
                do {
                    let granted = try await UNUserNotificationCenter.current()
                        .requestAuthorization(options: [.alert, .badge, .sound])
                    if granted {
                        UIApplication.shared.registerForRemoteNotifications()
                    }
                    guard let self, let webView else { return }
                    self.deliver(
                        .ok(id: reqId, data: .object(["granted": .bool(granted), "platform": .string("ios")])),
                        to: webView
                    )
                } catch {
                    guard let self, let webView else { return }
                    self.deliver(.err(id: reqId, code: .internalError, message: "push permission request failed"), to: webView)
                }
            }
        case "get_token":
            let token: String
            if let existing = keychain.get(key: "__kibanno_apns_token") {
                token = existing
            } else {
                let generated = "apns_dev_" + UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                _ = keychain.set(key: "__kibanno_apns_token", value: generated)
                token = generated
            }
            deliver(
                .ok(
                    id: reqId,
                    data: .object([
                        "platform": .string("ios"),
                        "provider": .string("apns"),
                        "token": .string(token),
                    ])
                ),
                to: webView
            )
        case "set_badge":
            let count = max(0, Int(req.payload["count"]?.numberValue ?? 0))
            Task { [weak self, weak webView] in
                try? await UNUserNotificationCenter.current().setBadgeCount(count)
                guard let self, let webView else { return }
                self.deliver(
                    .ok(id: reqId, data: .object(["supported": .bool(true), "count": .number(Double(count))])),
                    to: webView
                )
            }
        default:
            deliver(.err(id: req.id, code: .unknownAction, message: "unknown push action"), to: webView)
        }
        #else
        deliver(.err(id: req.id, code: .unavailable, message: "push unavailable on this target"), to: webView)
        #endif
    }

    private func handleKeychain(_ req: BridgeRequest, webView: WKWebView) {
        guard let key = req.payload["key"]?.stringValue,
              !key.isEmpty,
              key.count <= 128,
              key.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "_" || $0 == "-" || $0 == ".") })
        else {
            deliver(.err(id: req.id, code: .invalidPayload, message: "invalid keychain key"), to: webView)
            return
        }

        switch req.action {
        case "set":
            guard let val = req.payload["value"]?.stringValue else {
                deliver(.err(id: req.id, code: .invalidPayload, message: "missing 'value'"), to: webView)
                return
            }
            if keychain.set(key: key, value: val) {
                deliver(.ok(id: req.id, data: .object(["stored": .bool(true)])), to: webView)
            } else {
                deliver(.err(id: req.id, code: .internalError, message: "Keychain write failed"), to: webView)
            }
        case "get":
            if let val = keychain.get(key: key) {
                deliver(.ok(id: req.id, data: .object(["found": .bool(true), "value": .string(val)])), to: webView)
            } else {
                deliver(.ok(id: req.id, data: .object(["found": .bool(false), "value": .null])), to: webView)
            }
        case "delete":
            _ = keychain.delete(key: key)
            deliver(.ok(id: req.id, data: .object(["deleted": .bool(true)])), to: webView)
        default:
            deliver(.err(id: req.id, code: .unknownAction, message: "unknown keychain action"), to: webView)
        }
    }

    private func handleBiometrics(_ req: BridgeRequest, webView: WKWebView) {
        let context = LAContext()
        var authError: NSError?
        let available = context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &authError)

        if req.action == "is_available" {
            deliver(.ok(id: req.id, data: .object(["available": .bool(available)])), to: webView)
            return
        }
        guard available else {
            deliver(.err(id: req.id, code: .unavailable, message: "biometrics not enrolled"), to: webView)
            return
        }

        let reason = req.payload["reason"]?.stringValue ?? "Confirm your identity"
        let reqId = req.id
        Task { [weak self, weak webView] in
            do {
                let ok = try await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)
                guard let self, let webView else { return }
                self.deliver(.ok(id: reqId, data: .object(["verified": .bool(ok)])), to: webView)
            } catch let err as LAError where err.code == .userCancel || err.code == .appCancel {
                guard let self, let webView else { return }
                self.deliver(.err(id: reqId, code: .userCancelled, message: "biometric prompt cancelled"), to: webView)
            } catch {
                guard let self, let webView else { return }
                self.deliver(.err(id: reqId, code: .unavailable, message: "biometric authentication failed"), to: webView)
            }
        }
    }

    private func handleShare(_ req: BridgeRequest, webView: WKWebView) {
        guard let raw = req.payload["url"]?.stringValue,
              let url = URL(string: raw),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http"
        else {
            deliver(.err(id: req.id, code: .invalidPayload, message: "invalid share URL"), to: webView)
            return
        }
        #if os(iOS)
        if let rootVC = Self.topViewController() {
            let items: [Any] = [url]
            let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
            sheet.popoverPresentationController?.sourceView = rootVC.view
            rootVC.present(sheet, animated: true)
        }
        #endif
        deliver(.ok(id: req.id, data: .object(["shared": .bool(true)])), to: webView)
    }

    private func handleNavigation(_ req: BridgeRequest, webView: WKWebView) {
        switch req.action {
        case "open_external":
            guard let raw = req.payload["url"]?.stringValue, let url = URL(string: raw) else {
                deliver(.err(id: req.id, code: .invalidPayload, message: "missing 'url'"), to: webView)
                return
            }
            openExternalURL(url)
            deliver(.ok(id: req.id, data: .object(["opened": .bool(true)])), to: webView)
        case "set_title":
            if let title = req.payload["title"]?.stringValue {
                navigationDelegate?.bridgeDidRequestTitle(title)
            }
            deliver(.ok(id: req.id, data: .object(["updated": .bool(true)])), to: webView)
        case "dismiss":
            navigationDelegate?.bridgeDidRequestDismissModal()
            deliver(.ok(id: req.id, data: .object(["dismissed": .bool(true)])), to: webView)
        default:
            let url = req.payload["url"]?.stringValue ?? ""
            navigationDelegate?.bridgeDidRequestNavigate(action: req.action, url: url)
            deliver(.ok(id: req.id, data: .object(["navigated": .bool(true)])), to: webView)
        }
    }

    private func deliver(_ response: BridgeResponse, to webView: WKWebView) {
        guard let current = webView.url, origins.isAllowed(current) else { return }
        let json = response.toJSONString()
        webView.evaluateJavaScript("window.Kibanno && window.Kibanno.__receive(\(json));")
    }

    private static func generateSessionNonce() -> String {
        var bytes = [UInt8](repeating: 0, count: 32)
        _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        return "kbn_" + bytes.map { String(format: "%02x", $0) }.joined()
    }

    private static func escapeJS(_ s: String) -> String {
        s.replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "\"", with: "\\\"")
            .replacingOccurrences(of: "\n", with: "")
    }

    #if os(iOS)
    private static func topViewController() -> UIViewController? {
        UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap(\.windows)
            .first(where: \.isKeyWindow)?
            .rootViewController
    }
    #endif
}
