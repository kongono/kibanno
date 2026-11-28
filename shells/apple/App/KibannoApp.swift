#if os(iOS)
import Foundation
import KibannoProtocol
import KibannoShell
import SwiftUI

@main
struct KibannoStarterApp: App {
    private let manifest: KibannoManifest
    private let origins: OriginPolicy
    private let resolver: RouteResolver
    private let vault: AssetVault
    private let bridge: AppleBridgeController

    init() {
        guard let manifestURL = Bundle.main.url(forResource: "kibanno", withExtension: "json", subdirectory: "Resources")
                ?? Bundle.main.url(forResource: "kibanno", withExtension: "json"),
              let raw = try? String(contentsOf: manifestURL, encoding: .utf8),
              let parsed = try? KibannoManifest.fromJSONString(raw),
              let policy = try? OriginPolicy.fromManifest(parsed),
              let routeResolver = try? RouteResolver.fromManifest(parsed),
              let loadedVault = try? AssetVault.load(config: parsed.vault, reader: { relativePath in
                  let base = manifestURL.deletingLastPathComponent()
                  return try? Data(contentsOf: base.appendingPathComponent(relativePath))
              }),
              let controller = try? AppleBridgeController(manifest: parsed, origins: policy, vault: loadedVault)
        else {
            fatalError("Kibanno failed to load and verify bundled kibanno.json or SHA-384 asset vault.")
        }
        self.manifest = parsed
        self.origins = policy
        self.resolver = routeResolver
        self.vault = loadedVault
        self.bridge = controller
    }

    var body: some Scene {
        WindowGroup {
            if let shell = try? KibannoShellView(
                manifest: manifest,
                origins: origins,
                resolver: resolver,
                vault: vault,
                bridge: bridge
            ) {
                shell
            }
        }
    }
}
#endif
