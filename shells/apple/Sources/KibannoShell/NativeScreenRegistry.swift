#if os(iOS)
import Foundation
import KibannoProtocol
import SwiftUI

@MainActor
public struct NativeScreenContext {
    public let screenName: String
    public let routeURL: URL
    public let origins: OriginPolicy
    public let onNavigate: @MainActor (URL) -> Void
    public let onClose: @MainActor () -> Void

    public init(
        screenName: String,
        routeURL: URL,
        origins: OriginPolicy,
        onNavigate: @escaping @MainActor (URL) -> Void,
        onClose: @escaping @MainActor () -> Void
    ) {
        self.screenName = screenName
        self.routeURL = routeURL
        self.origins = origins
        self.onNavigate = onNavigate
        self.onClose = onClose
    }
}

public typealias NativeScreenBuilder = @MainActor (NativeScreenContext) -> AnyView

/// Extensible pure-native SwiftUI escape-hatch registry paired with `#[NativeScreen('...')]`.
@MainActor
public final class NativeScreenRegistry {
    private var builders: [String: NativeScreenBuilder]

    public init(initial: [String: NativeScreenBuilder] = NativeScreenRegistry.defaultScreens()) {
        self.builders = initial
    }

    @discardableResult
    public func register<V: View>(_ name: String, @ViewBuilder builder: @escaping @MainActor (NativeScreenContext) -> V) -> Self {
        builders[name] = { ctx in AnyView(builder(ctx)) }
        return self
    }

    public func view(for context: NativeScreenContext) -> AnyView {
        if let build = builders[context.screenName] {
            return build(context)
        }
        return AnyView(UnregisteredNativeScreenView(context: context))
    }

    public static func defaultScreens() -> [String: NativeScreenBuilder] {
        [
            "QrLoginScanner": { ctx in AnyView(BuiltInQrLoginScreenView(context: ctx)) },
        ]
    }
}

private struct BuiltInQrLoginScreenView: View {
    let context: NativeScreenContext
    @State private var scannedURL: String = ""
    @State private var errorMessage: String?

    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: "qrcode.viewfinder")
                .font(.system(size: 44))
                .foregroundStyle(.tint)
            Text("Approve Desktop Sign-In")
                .font(.title3.bold())
            Text("Scan or paste a pinned Kongono QR login URL to approve sign-in securely.")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
            TextField("QR Login URL", text: $scannedURL)
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
            if let err = errorMessage {
                Text(err)
                    .font(.caption)
                    .foregroundStyle(.red)
            }
            HStack(spacing: 12) {
                Button("Verify & Continue") {
                    let trimmed = scannedURL.trimmingCharacters(in: .whitespacesAndNewlines)
                    if let target = URL(string: trimmed), context.origins.isAllowed(target) {
                        context.onNavigate(target)
                    } else {
                        errorMessage = "Blocked: QR URL is not on a pinned Kibanno origin."
                    }
                }
                .buttonStyle(.borderedProminent)
                Button("Cancel", action: context.onClose)
                    .buttonStyle(.bordered)
            }
        }
        .padding(24)
    }
}

private struct UnregisteredNativeScreenView: View {
    let context: NativeScreenContext

    var body: some View {
        ContentUnavailableView {
            Label("Native Screen: \(context.screenName)", systemImage: "square.stack.3d.up")
        } description: {
            Text("Register '\(context.screenName)' in NativeScreenRegistry to mount your pure SwiftUI view.")
        } actions: {
            Button("Return to App", action: context.onClose)
                .buttonStyle(.borderedProminent)
        }
    }
}
#endif
