#if os(iOS)
import AVFoundation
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
        ScrollView {
            VStack(spacing: 16) {
                HStack(spacing: 8) {
                    Image(systemName: "qrcode.viewfinder")
                        .font(.title2)
                        .foregroundStyle(.tint)
                    Text("Live Camera QR Sign-In")
                        .font(.title3.bold())
                }

                #if !targetEnvironment(simulator)
                AVFoundationQrPreview(onDetected: handleScanned)
                    .frame(height: 260)
                    .clipShape(RoundedRectangle(cornerRadius: 16))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16)
                            .stroke(Color.accentColor, lineWidth: 2)
                    )
                #else
                RoundedRectangle(cornerRadius: 16)
                    .fill(Color.secondary.opacity(0.15))
                    .frame(height: 160)
                    .overlay(
                        VStack(spacing: 8) {
                            Image(systemName: "camera.viewfinder")
                                .font(.largeTitle)
                                .foregroundStyle(.secondary)
                            Text("Camera preview active on physical iPhone / iPad")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    )
                #endif

                Text("Scan or paste a pinned QR login URL — unpinned origins fail closed.")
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
                        handleScanned(scannedURL)
                    }
                    .buttonStyle(.borderedProminent)
                    Button("Cancel", action: context.onClose)
                        .buttonStyle(.bordered)
                }
            }
            .padding(24)
        }
    }

    private func handleScanned(_ raw: String) {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if let target = URL(string: trimmed), context.origins.isAllowed(target) {
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            context.onNavigate(target)
        } else {
            errorMessage = "Blocked: QR URL is not on a pinned Kibanno origin."
        }
    }
}

#if !targetEnvironment(simulator)
private struct AVFoundationQrPreview: UIViewControllerRepresentable {
    let onDetected: @MainActor (String) -> Void

    func makeUIViewController(context: Context) -> QrCameraController {
        QrCameraController(onDetected: onDetected)
    }

    func updateUIViewController(_ uiViewController: QrCameraController, context: Context) {}
}

@MainActor
private final class QrCameraController: UIViewController, @preconcurrency AVCaptureMetadataOutputObjectsDelegate {
    private let onDetected: @MainActor (String) -> Void
    private let session = AVCaptureSession()
    private var previewLayer: AVCaptureVideoPreviewLayer?
    private var didEmit = false

    init(onDetected: @escaping @MainActor (String) -> Void) {
        self.onDetected = onDetected
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        guard let device = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device),
              session.canAddInput(input)
        else { return }

        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        if session.canAddOutput(output) {
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: DispatchQueue.main)
            output.metadataObjectTypes = [.qr]
        }

        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = view.bounds
        view.layer.addSublayer(layer)
        previewLayer = layer
        session.startRunning()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer?.frame = view.bounds
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        if session.isRunning {
            session.stopRunning()
        }
    }

    func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput metadataObjects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        guard !didEmit,
              let readable = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
              let value = readable.stringValue
        else { return }
        didEmit = true
        onDetected(value)
    }
}
#endif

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
