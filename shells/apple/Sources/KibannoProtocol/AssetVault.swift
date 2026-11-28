import CryptoKit
import Foundation

public struct LoadedAsset: Sendable, Equatable {
    public let contentType: String
    public let sha384: String
    public let bytes: Data

    public init(contentType: String, sha384: String, bytes: Data) {
        self.contentType = contentType
        self.sha384 = sha384
        self.bytes = bytes
    }
}

/// Verified in-memory static asset vault served at 0 ms via `WKURLSchemeHandler`.
public struct AssetVault: Sendable {
    private let assets: [String: LoadedAsset]

    public var count: Int { assets.count }

    public func get(_ urlPath: String) -> LoadedAsset? {
        let clean = urlPath.split(separator: "?", maxSplits: 1).first.map(String.init) ?? urlPath
        return assets[clean]
    }

    public static func computeSHA384SRI(_ data: Data) -> String {
        let digest = SHA384.hash(data: data)
        return "sha384-" + Data(digest).base64EncodedString()
    }

    public static func verifySHA384SRI(_ data: Data, expectedSRI: String) -> Bool {
        let actual = Array(computeSHA384SRI(data).utf8)
        let expected = Array(expectedSRI.utf8)
        return constantTimeEqual(actual, expected)
    }

    public static func load(config: VaultConfig, reader: (String) -> Data?) throws -> AssetVault {
        guard config.enabled else { return AssetVault(assets: [:]) }
        var map: [String: LoadedAsset] = [:]
        for entry in config.assets {
            guard !entry.localFile.contains(".."),
                  !entry.localFile.hasPrefix("/"),
                  !entry.localFile.hasPrefix("\\")
            else {
                throw ProtocolError.invalidVaultAsset(urlPath: entry.urlPath, reason: "path traversal rejected")
            }
            guard let bytes = reader(entry.localFile) else {
                throw ProtocolError.invalidVaultAsset(urlPath: entry.urlPath, reason: "asset '\(entry.localFile)' not found")
            }
            guard verifySHA384SRI(bytes, expectedSRI: entry.sha384) else {
                throw ProtocolError.vaultIntegrityMismatch(urlPath: entry.urlPath)
            }
            map[entry.urlPath] = LoadedAsset(
                contentType: entry.contentType,
                sha384: entry.sha384,
                bytes: bytes
            )
        }
        return AssetVault(assets: map)
    }
}
