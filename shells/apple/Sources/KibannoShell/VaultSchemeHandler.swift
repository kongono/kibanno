import Foundation
import KibannoProtocol
import WebKit

/// In-process `WKURLSchemeHandler` serving SHA-384 verified `AssetVault` entries at 0 ms (`kibanno-vault://`).
public final class VaultSchemeHandler: NSObject, WKURLSchemeHandler {
    private let vault: AssetVault

    public init(vault: AssetVault) {
        self.vault = vault
    }

    public func webView(_ webView: WKWebView, start urlSchemeTask: any WKURLSchemeTask) {
        guard let url = urlSchemeTask.request.url else {
            urlSchemeTask.didFailWithError(URLError(.badURL))
            return
        }

        if let asset = vault.get(url.path) {
            let response = HTTPURLResponse(
                url: url,
                statusCode: 200,
                httpVersion: "HTTP/1.1",
                headerFields: [
                    "Content-Type": asset.contentType,
                    "Cache-Control": "public, max-age=31536000, immutable",
                    "X-Content-Type-Options": "nosniff",
                    "X-Kibanno-Vault": "hit",
                ]
            )!
            urlSchemeTask.didReceive(response)
            urlSchemeTask.didReceive(asset.bytes)
            urlSchemeTask.didFinish()
        } else {
            let response = HTTPURLResponse(
                url: url,
                statusCode: 404,
                httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "text/plain; charset=utf-8"]
            )!
            urlSchemeTask.didReceive(response)
            urlSchemeTask.didReceive(Data("Asset not found in Kibanno Vault".utf8))
            urlSchemeTask.didFinish()
        }
    }

    public func webView(_ webView: WKWebView, stop urlSchemeTask: any WKURLSchemeTask) {}
}
