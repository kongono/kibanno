package dev.kibanno.protocol

import java.net.URI

data class ResolvedRoute(
    val presentation: Presentation,
    val nativeScreen: String? = null,
    val title: String? = null,
    val pullToRefresh: Boolean = true,
    val snapshotCache: Boolean = true,
    val matchedPattern: String? = null,
)

/**
 * Deterministic tri-form-factor route presentation resolver.
 * Non-pinned origins ALWAYS resolve to `Presentation.EXTERNAL`.
 */
class RouteResolver private constructor(
    private val origins: OriginPolicy,
    private val rules: List<CompiledRule>,
) {
    private data class CompiledRule(
        val rule: RouteRule,
        val hostRegex: Regex?,
        val pathRegex: Regex,
    )

    fun resolve(uri: URI, formFactor: FormFactor): ResolvedRoute {
        if (!origins.isAllowed(uri)) {
            return ResolvedRoute(
                presentation = Presentation.EXTERNAL,
                pullToRefresh = false,
                snapshotCache = false,
            )
        }

        val host = uri.host?.trimEnd('.')?.lowercase().orEmpty()
        val path = normalizePath(uri.path.orEmpty())

        for (compiled in rules) {
            if (compiled.hostRegex != null && !compiled.hostRegex.matches(host)) {
                continue
            }
            if (compiled.pathRegex.matches(path)) {
                return ResolvedRoute(
                    presentation = compiled.rule.presentationFor(formFactor),
                    nativeScreen = compiled.rule.nativeScreen,
                    title = compiled.rule.title,
                    pullToRefresh = compiled.rule.pullToRefresh,
                    snapshotCache = compiled.rule.snapshotCache,
                    matchedPattern = compiled.rule.pattern,
                )
            }
        }

        val fallback = when (formFactor) {
            FormFactor.PHONE, FormFactor.TABLET -> Presentation.PUSH
            FormFactor.DESKTOP -> Presentation.REPLACE
        }
        return ResolvedRoute(presentation = fallback)
    }

    fun resolveString(rawUrl: String, formFactor: FormFactor): ResolvedRoute {
        return try {
            resolve(URI(rawUrl.trim()), formFactor)
        } catch (_: Exception) {
            ResolvedRoute(presentation = Presentation.EXTERNAL, pullToRefresh = false, snapshotCache = false)
        }
    }

    companion object {
        fun fromManifest(manifest: KibannoManifest): RouteResolver {
            val origins = OriginPolicy.fromManifest(manifest)
            val compiled = manifest.routes.map { rule ->
                CompiledRule(
                    rule = rule,
                    hostRegex = rule.host?.let { compileHostPattern(it) },
                    pathRegex = compilePathPattern(rule.pattern),
                )
            }
            return RouteResolver(origins, compiled)
        }

        private fun normalizePath(path: String): String {
            if (path.isEmpty() || path == "/") return "/"
            val trimmed = path.trimEnd('/')
            return when {
                trimmed.isEmpty() -> "/"
                trimmed.startsWith("/") -> trimmed
                else -> "/$trimmed"
            }
        }

        private fun compilePathPattern(pattern: String): Regex {
            val normalized = normalizePath(pattern)
            val sb = StringBuilder("^")
            var i = 0
            while (i < normalized.length) {
                val c = normalized[i]
                if (c == '{') {
                    val end = findBalancedBrace(normalized, i)
                        ?: throw ProtocolException("unclosed '{' in path pattern '$pattern'")
                    val inner = normalized.substring(i + 1, end)
                    val colon = inner.indexOf(':')
                    if (colon >= 0) {
                        sb.append("(?:").append(inner.substring(colon + 1)).append(")")
                    } else {
                        sb.append("[^/]+")
                    }
                    i = end + 1
                } else if (c == '*') {
                    sb.append(".*")
                    i += 1
                } else {
                    sb.append(Regex.escape(c.toString()))
                    i += 1
                }
            }
            sb.append("$")
            return Regex(sb.toString())
        }

        private fun compileHostPattern(host: String): Regex {
            val clean = host.trim().trimEnd('.').lowercase()
            val sb = StringBuilder("^")
            var i = 0
            while (i < clean.length) {
                val c = clean[i]
                if (c == '{') {
                    val end = findBalancedBrace(clean, i)
                        ?: throw ProtocolException("unclosed '{' in host pattern '$host'")
                    val inner = clean.substring(i + 1, end)
                    val colon = inner.indexOf(':')
                    if (colon >= 0) {
                        sb.append("(?:").append(inner.substring(colon + 1)).append(")")
                    } else {
                        sb.append("[a-z0-9](?:[a-z0-9-]*[a-z0-9])?")
                    }
                    i = end + 1
                } else {
                    sb.append(Regex.escape(c.toString()))
                    i += 1
                }
            }
            sb.append("$")
            return Regex(sb.toString())
        }

        private fun findBalancedBrace(src: String, start: Int): Int? {
            var depth = 0
            for (j in start until src.length) {
                when (src[j]) {
                    '{' -> depth++
                    '}' -> {
                        depth--
                        if (depth == 0) return j
                    }
                }
            }
            return null
        }
    }
}
