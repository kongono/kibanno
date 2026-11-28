package dev.kibanno.protocol

import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.util.Base64

data class LoadedAsset(
    val contentType: String,
    val sha384: String,
    val bytes: ByteArray,
)

/**
 * Verified in-memory static asset vault served at 0 ms by WebView shouldInterceptRequest.
 */
class AssetVault private constructor(
    private val assets: Map<String, LoadedAsset>,
) {
    fun get(urlPath: String): LoadedAsset? {
        val clean = urlPath.substringBefore('?')
        return assets[clean]
    }

    val size: Int get() = assets.size

    companion object {
        fun computeSha384Sri(bytes: ByteArray): String {
            val digest = MessageDigest.getInstance("SHA-384").digest(bytes)
            return "sha384-" + Base64.getEncoder().encodeToString(digest)
        }

        fun verifySha384Sri(bytes: ByteArray, expectedSri: String): Boolean {
            val actual = computeSha384Sri(bytes).toByteArray(StandardCharsets.UTF_8)
            val expected = expectedSri.toByteArray(StandardCharsets.UTF_8)
            return MessageDigest.isEqual(actual, expected)
        }

        fun load(config: VaultConfig, reader: (String) -> ByteArray?): AssetVault {
            if (!config.enabled) return AssetVault(emptyMap())
            val map = HashMap<String, LoadedAsset>(config.assets.size)
            for (entry in config.assets) {
                if (entry.localFile.contains("..") ||
                    entry.localFile.startsWith("/") ||
                    entry.localFile.startsWith("\\")
                ) {
                    throw ProtocolException("path traversal rejected for '${entry.urlPath}'")
                }
                val bytes = reader(entry.localFile)
                    ?: throw ProtocolException("vault asset '${entry.localFile}' not found")
                if (!verifySha384Sri(bytes, entry.sha384)) {
                    throw ProtocolException("vault SHA-384 integrity mismatch for '${entry.urlPath}'")
                }
                map[entry.urlPath] = LoadedAsset(
                    contentType = entry.contentType,
                    sha384 = entry.sha384,
                    bytes = bytes,
                )
            }
            return AssetVault(map)
        }
    }
}
