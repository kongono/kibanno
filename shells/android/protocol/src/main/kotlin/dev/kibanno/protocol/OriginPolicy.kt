package dev.kibanno.protocol

import java.net.URI

/**
 * Fail-closed origin allowlist matching Rust `kibanno_protocol::OriginPolicy` 1:1.
 */
class OriginPolicy private constructor(
    private val allowed: List<PinnedOrigin>,
) {
    private data class PinnedOrigin(
        val scheme: String,
        val host: String,
        val port: Int,
        val rawUri: URI,
    )

    fun primaryUri(): URI? = allowed.firstOrNull()?.rawUri

    fun isAllowed(uri: URI): Boolean {
        val scheme = uri.scheme?.lowercase() ?: return false
        if (scheme != "https" && scheme != "http") return false
        if (!uri.rawUserInfo.isNullOrEmpty()) return false
        val rawHost = uri.host ?: return false
        val host = rawHost.trimEnd('.').lowercase()
        val port = effectivePort(scheme, uri.port)
        return allowed.any { it.scheme == scheme && it.host == host && it.port == port }
    }

    fun isAllowedString(raw: String): Boolean {
        return try {
            isAllowed(URI(raw.trim()))
        } catch (_: Exception) {
            false
        }
    }

    fun isAllHttps(): Boolean = allowed.all { it.scheme == "https" }

    companion object {
        fun fromManifest(manifest: KibannoManifest): OriginPolicy = parse(manifest.origins)

        fun parse(origins: List<String>): OriginPolicy {
            if (origins.isEmpty()) {
                throw ProtocolException("origins allowlist cannot be empty")
            }

            val parsedList = origins.map { raw ->
                val trimmed = raw.trim()
                if (trimmed.contains('*')) {
                    throw ProtocolException("wildcard origin '$raw' is forbidden; pin exact origins")
                }
                val uri = try {
                    URI(trimmed)
                } catch (e: Exception) {
                    throw ProtocolException("malformed origin '$raw': ${e.message}")
                }
                val scheme = uri.scheme?.lowercase()
                    ?: throw ProtocolException("origin '$raw' missing scheme")
                if (scheme != "https" && scheme != "http") {
                    throw ProtocolException("origin '$raw' must use https:// (or loopback http://)")
                }
                if (!uri.rawUserInfo.isNullOrEmpty()) {
                    throw ProtocolException("userinfo credentials are forbidden in origin '$raw'")
                }
                val path = uri.rawPath.orEmpty()
                if ((path.isNotEmpty() && path != "/") || uri.rawQuery != null || uri.rawFragment != null) {
                    throw ProtocolException("origin '$raw' must not contain path, query, or fragment")
                }
                val host = uri.host?.trimEnd('.')?.lowercase()
                    ?: throw ProtocolException("origin '$raw' missing host")
                if (scheme == "http" && !isLoopback(host)) {
                    throw ProtocolException(
                        "plain http:// origin '$raw' is only allowed for localhost / 127.0.0.1 / [::1]",
                    )
                }
                PinnedOrigin(
                    scheme = scheme,
                    host = host,
                    port = effectivePort(scheme, uri.port),
                    rawUri = uri,
                )
            }
            return OriginPolicy(parsedList)
        }

        private fun effectivePort(scheme: String, port: Int): Int = when {
            port > 0 -> port
            scheme == "https" -> 443
            else -> 80
        }

        private fun isLoopback(host: String): Boolean =
            host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1"
    }
}
