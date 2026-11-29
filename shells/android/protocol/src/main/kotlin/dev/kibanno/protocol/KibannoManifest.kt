package dev.kibanno.protocol

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI

const val PROTOCOL_VERSION = 1

class ProtocolException(message: String) : IllegalArgumentException(message)

@Serializable
enum class FormFactor {
    @SerialName("phone") PHONE,
    @SerialName("tablet") TABLET,
    @SerialName("desktop") DESKTOP,
}

@Serializable
enum class ColorScheme {
    @SerialName("system") SYSTEM,
    @SerialName("light") LIGHT,
    @SerialName("dark") DARK,
}

@Serializable
enum class Capability(val wireName: String, val allowedActions: Set<String>) {
    @SerialName("navigation")
    NAVIGATION(
        "navigation",
        setOf("push", "replace", "pop", "modal", "dismiss", "open_external", "select_tab", "set_title"),
    ),
    @SerialName("haptics")
    HAPTICS("haptics", setOf("impact", "selection", "notification")),
    @SerialName("biometrics")
    BIOMETRICS("biometrics", setOf("is_available", "verify")),
    @SerialName("keychain")
    KEYCHAIN("keychain", setOf("get", "set", "delete")),
    @SerialName("push")
    PUSH("push", setOf("request_permission", "get_token", "set_badge")),
    @SerialName("share")
    SHARE("share", setOf("open")),
    @SerialName("clipboard")
    CLIPBOARD("clipboard", setOf("write", "read")),
    @SerialName("qr")
    QR("qr", setOf("scan")),
    @SerialName("device")
    DEVICE("device", setOf("info")),
    @SerialName("network")
    NETWORK("network", setOf("status")),
    @SerialName("desktop.tray")
    DESKTOP_TRAY("desktop.tray", setOf("set_tooltip", "set_badge")),
    @SerialName("desktop.window")
    DESKTOP_WINDOW("desktop.window", setOf("set_title", "open_window", "focus", "minimize", "toggle_fullscreen")),
    @SerialName("desktop.notifications")
    DESKTOP_NOTIFICATIONS("desktop.notifications", setOf("notify")),
}

@Serializable
enum class PhoneChrome {
    @SerialName("bottom_tabs") BOTTOM_TABS,
    @SerialName("stack_only") STACK_ONLY,
}

@Serializable
enum class TabletChrome {
    @SerialName("rail") RAIL,
    @SerialName("split_view") SPLIT_VIEW,
    @SerialName("bottom_tabs") BOTTOM_TABS,
}

@Serializable
enum class DesktopChrome {
    @SerialName("sidebar") SIDEBAR,
    @SerialName("top_tabs") TOP_TABS,
    @SerialName("minimal") MINIMAL,
}

@Serializable
enum class Presentation {
    @SerialName("push") PUSH,
    @SerialName("replace") REPLACE,
    @SerialName("detail") DETAIL,
    @SerialName("modal") MODAL,
    @SerialName("sheet") SHEET,
    @SerialName("window") WINDOW,
    @SerialName("external") EXTERNAL,
    @SerialName("native") NATIVE,
}

@Serializable
data class AppConfig(
    val id: String,
    val name: String,
    val version: String = "0.1.0",
    @SerialName("start_url") val startUrl: String,
    @SerialName("theme_color") val themeColor: String? = null,
    @SerialName("background_color") val backgroundColor: String? = null,
    val icon: String? = null,
    @SerialName("color_scheme") val colorScheme: ColorScheme = ColorScheme.SYSTEM,
)

@Serializable
data class NavTab(
    val id: String,
    val label: String,
    val path: String,
    val icon: String,
    @SerialName("badge_endpoint") val badgeEndpoint: String? = null,
)

@Serializable
data class NavigationConfig(
    val phone: PhoneChrome = PhoneChrome.BOTTOM_TABS,
    val tablet: TabletChrome = TabletChrome.RAIL,
    val desktop: DesktopChrome = DesktopChrome.SIDEBAR,
    val tabs: List<NavTab> = emptyList(),
)

@Serializable
data class RouteRule(
    val pattern: String,
    val host: String? = null,
    val phone: Presentation = Presentation.PUSH,
    val tablet: Presentation = Presentation.PUSH,
    val desktop: Presentation = Presentation.REPLACE,
    @SerialName("native_screen") val nativeScreen: String? = null,
    val title: String? = null,
    @SerialName("pull_to_refresh") val pullToRefresh: Boolean = true,
    @SerialName("snapshot_cache") val snapshotCache: Boolean = true,
) {
    fun presentationFor(formFactor: FormFactor): Presentation = when (formFactor) {
        FormFactor.PHONE -> phone
        FormFactor.TABLET -> tablet
        FormFactor.DESKTOP -> desktop
    }
}

@Serializable
data class VaultAsset(
    @SerialName("url_path") val urlPath: String,
    @SerialName("local_file") val localFile: String,
    val sha384: String,
    @SerialName("content_type") val contentType: String,
)

@Serializable
data class VaultConfig(
    val enabled: Boolean = true,
    val assets: List<VaultAsset> = emptyList(),
)

@Serializable
data class DeepLinksConfig(
    @SerialName("apple_team_id") val appleTeamId: String? = null,
    @SerialName("android_sha256_fingerprints") val androidSha256Fingerprints: List<String> = emptyList(),
    val paths: List<String> = emptyList(),
)

@Serializable
enum class SidecarMode {
    @SerialName("local_frankenphp") LOCAL_FRANKENPHP,
    @SerialName("local_php") LOCAL_PHP,
}

@Serializable
data class SidecarConfig(
    val mode: SidecarMode,
    val binary: String? = null,
    val docroot: String,
    @SerialName("router_script") val routerScript: String? = null,
    val port: Int = 0,
    @SerialName("health_path") val healthPath: String = "/.well-known/kibanno.json",
)

@Serializable
data class DesktopConfig(
    val width: Int = 1280,
    val height: Int = 820,
    @SerialName("min_width") val minWidth: Int = 760,
    @SerialName("min_height") val minHeight: Int = 540,
    val tray: Boolean = false,
    @SerialName("single_instance") val singleInstance: Boolean = true,
    val sidecar: SidecarConfig? = null,
)

@Serializable
data class KibannoManifest(
    val protocol: Int,
    val app: AppConfig,
    val origins: List<String>,
    val capabilities: List<Capability>,
    val navigation: NavigationConfig = NavigationConfig(),
    val routes: List<RouteRule> = emptyList(),
    val vault: VaultConfig = VaultConfig(),
    @SerialName("deep_links") val deepLinks: DeepLinksConfig = DeepLinksConfig(),
    val desktop: DesktopConfig = DesktopConfig(),
) {
    fun hasCapability(cap: Capability): Boolean = capabilities.contains(cap)

    fun resolvedStartUrl(): URI {
        val policy = OriginPolicy.fromManifest(this)
        val raw = app.startUrl.trim()
        val resolved = try {
            if (raw.startsWith("/")) {
                val primary = policy.primaryUri() ?: throw ProtocolException("origins allowlist cannot be empty")
                primary.resolve(raw)
            } else {
                URI(raw)
            }
        } catch (e: Exception) {
            throw ProtocolException("start_url '${app.startUrl}' is malformed: ${e.message}")
        }
        if (!policy.isAllowed(resolved)) {
            throw ProtocolException("start_url '${app.startUrl}' is not allowed by pinned origins")
        }
        return resolved
    }

    fun validate() {
        if (protocol != PROTOCOL_VERSION) {
            throw ProtocolException("unsupported protocol version $protocol (expected $PROTOCOL_VERSION)")
        }
        if (!APP_ID_REGEX.matches(app.id)) {
            throw ProtocolException("invalid app id '${app.id}': must be reverse-DNS lowercase")
        }
        val cleanName = app.name.trim()
        if (cleanName.isEmpty() || cleanName.length > 64) {
            throw ProtocolException("invalid app name: must be 1..64 characters")
        }
        resolvedStartUrl()
        validateTabs()
        validateRoutes()
        validateVault()
        validateDeepLinks()
    }

    private fun validateTabs() {
        if (navigation.tabs.size > 8) {
            throw ProtocolException("maximum of 8 navigation tabs allowed")
        }
        val seen = HashSet<String>()
        for (tab in navigation.tabs) {
            if (!ID_REGEX.matches(tab.id)) {
                throw ProtocolException("invalid navigation tab id '${tab.id}'")
            }
            if (!seen.add(tab.id)) {
                throw ProtocolException("duplicate navigation tab id '${tab.id}'")
            }
            if (tab.label.trim().isEmpty() || tab.label.length > 24) {
                throw ProtocolException("invalid tab label for '${tab.id}'")
            }
            if (!tab.path.startsWith("/")) {
                throw ProtocolException("tab '${tab.id}' path must start with '/'")
            }
        }
    }

    private fun validateRoutes() {
        for (route in routes) {
            if (!route.pattern.startsWith("/")) {
                throw ProtocolException("route pattern '${route.pattern}' must start with '/'")
            }
            val usesNative = route.phone == Presentation.NATIVE ||
                route.tablet == Presentation.NATIVE ||
                route.desktop == Presentation.NATIVE
            if (usesNative) {
                val screen = route.nativeScreen
                if (screen == null || !SCREEN_REGEX.matches(screen)) {
                    throw ProtocolException("native route '${route.pattern}' requires a valid native_screen")
                }
            }
            if (route.phone == Presentation.DETAIL || route.phone == Presentation.WINDOW) {
                throw ProtocolException("phone presentation cannot be detail or window on '${route.pattern}'")
            }
            if (route.tablet == Presentation.WINDOW) {
                throw ProtocolException("tablet presentation cannot be window on '${route.pattern}'")
            }
            if (route.desktop == Presentation.SHEET) {
                throw ProtocolException("desktop presentation cannot be sheet on '${route.pattern}'")
            }
        }
    }

    private fun validateVault() {
        val seen = HashSet<String>()
        for (asset in vault.assets) {
            if (!asset.urlPath.startsWith("/") || asset.urlPath.contains("..")) {
                throw ProtocolException("invalid vault url_path '${asset.urlPath}'")
            }
            if (!seen.add(asset.urlPath)) {
                throw ProtocolException("duplicate vault url_path '${asset.urlPath}'")
            }
            if (asset.localFile.isBlank() ||
                asset.localFile.contains("..") ||
                asset.localFile.startsWith("/") ||
                asset.localFile.startsWith("\\")
            ) {
                throw ProtocolException("invalid vault local_file '${asset.localFile}'")
            }
            if (!SRI_REGEX.matches(asset.sha384)) {
                throw ProtocolException("invalid SHA-384 SRI on '${asset.urlPath}'")
            }
        }
    }

    private fun validateDeepLinks() {
        deepLinks.appleTeamId?.let { team ->
            if (!APPLE_TEAM_REGEX.matches(team)) {
                throw ProtocolException("apple_team_id must be 10 uppercase alphanumeric characters")
            }
        }
        for (fp in deepLinks.androidSha256Fingerprints) {
            if (!SHA256_FP_REGEX.matches(fp)) {
                throw ProtocolException("invalid Android SHA-256 fingerprint '$fp'")
            }
        }
    }

    companion object {
        private val JSON = Json {
            ignoreUnknownKeys = false
            explicitNulls = false
        }

        private val APP_ID_REGEX = Regex("^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$")
        private val ID_REGEX = Regex("^[a-z][a-z0-9_-]{0,31}$")
        private val SCREEN_REGEX = Regex("^[A-Za-z][A-Za-z0-9_]{1,63}$")
        private val SRI_REGEX = Regex("^sha384-[A-Za-z0-9+/=]{64}$")
        private val APPLE_TEAM_REGEX = Regex("^[A-Z0-9]{10}$")
        private val SHA256_FP_REGEX = Regex("^([0-9A-Fa-f]{2}:){31}[0-9A-Fa-f]{2}$")

        fun fromJsonString(raw: String): KibannoManifest {
            val clean = raw.removePrefix("\uFEFF")
            val manifest = try {
                JSON.decodeFromString(serializer(), clean)
            } catch (e: Exception) {
                throw ProtocolException("invalid manifest JSON: ${e.message}")
            }
            manifest.validate()
            return manifest
        }
    }
}
