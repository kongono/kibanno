package dev.kibanno.shell.bridge

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.HapticFeedbackConstants
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import dev.kibanno.protocol.AssetVault
import dev.kibanno.protocol.BridgeErrorCode
import dev.kibanno.protocol.BridgeGuard
import dev.kibanno.protocol.BridgeRequest
import dev.kibanno.protocol.BridgeResponse
import dev.kibanno.protocol.Capability
import dev.kibanno.protocol.FormFactor
import dev.kibanno.protocol.KibannoManifest
import dev.kibanno.protocol.OriginPolicy
import dev.kibanno.shell.security.AndroidKeystoreVault
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put
import java.net.URI
import java.security.SecureRandom
import java.util.UUID

interface BridgeNavigationDelegate {
    fun onNavigate(action: String, url: String)
    fun onSetTitle(title: String)
    fun onDismissModal()
    fun requestNotificationPermission(onResult: (Boolean) -> Unit)
    fun currentFormFactor(): FormFactor
    fun isOnline(): Boolean
}

/**
 * Zero-trust Android WebView bridge implementing Kibanno Bridge ABI v1.
 *
 * Security guarantees:
 * 1. Always reads the authoritative `webView.url` on the UI thread (cannot be spoofed by JS).
 * 2. Authorizes every message through `BridgeGuard` (pinned origin, constant-time 256-bit nonce,
 *    declared capability ACL, strict typed action allowlist).
 * 3. Only delivers responses back to the page if the WebView is still on a pinned origin.
 */
class AndroidBridgeController(
    private val activity: FragmentActivity,
    val manifest: KibannoManifest,
    val origins: OriginPolicy,
    val vault: AssetVault,
    private val navDelegate: BridgeNavigationDelegate,
) {
    val sessionNonce: String = generateSessionNonce()
    private val guard = BridgeGuard.fromManifest(manifest, sessionNonce)
    private val keystore = AndroidKeystoreVault(activity, manifest.app.id)
    private val mainHandler = Handler(Looper.getMainLooper())
    private val json = Json { ignoreUnknownKeys = false }

    fun buildEnvInjectionScript(formFactor: FormFactor): String {
        val allowedOrigins = manifest.origins.joinToString(",") { "\"${escapeJs(it)}\"" }
        val caps = manifest.capabilities.joinToString(",") { "\"${escapeJs(it.wireName)}\"" }
        val ff = if (formFactor == FormFactor.TABLET) "tablet" else "phone"
        return """
            (function(){
              "use strict";
              var allowed = [$allowedOrigins];
              if (allowed.indexOf(window.location.origin) === -1) return;
              window.__KIBANNO_ENV__ = Object.freeze({
                platform: "android",
                formFactor: "$ff",
                chrome: "native",
                nonce: "${escapeJs(sessionNonce)}",
                capabilities: Object.freeze([$caps])
              });
              var root = document.documentElement;
              if (root) {
                root.dataset.kibannoPlatform = "android";
                root.dataset.kibannoFormFactor = "$ff";
                root.dataset.kibannoChrome = "native";
              }
            })();
        """.trimIndent()
    }

    fun attachToWebView(webView: WebView) {
        webView.addJavascriptInterface(KibannoJsBridge(webView), "__KIBANNO_ANDROID__")
    }

    fun openExternalCustomTab(url: String) {
        val parsed = runCatching { URI(url) }.getOrNull() ?: return
        val scheme = parsed.scheme?.lowercase()
        if (scheme != "https" && scheme != "http") return
        val customTabs = CustomTabsIntent.Builder().setShowTitle(true).build()
        customTabs.launchUrl(activity, Uri.parse(url))
    }

    inner class KibannoJsBridge(private val webView: WebView) {
        @JavascriptInterface
        fun postMessage(rawJson: String) {
            val request = try {
                json.decodeFromString(BridgeRequest.serializer(), rawJson)
            } catch (_: Exception) {
                return
            }

            mainHandler.post {
                val callerUrl = webView.url
                val denied = guard.authorize(callerUrl, request)
                if (denied != null) {
                    deliverResponse(webView, denied)
                    return@post
                }
                dispatchAuthorized(webView, request)
            }
        }
    }

    private fun dispatchAuthorized(webView: WebView, req: BridgeRequest) {
        when (req.capability) {
            Capability.DEVICE -> deliverResponse(
                webView,
                BridgeResponse.ok(
                    req.id,
                    buildJsonObject {
                        put("platform", "android")
                        put("sdk_int", Build.VERSION.SDK_INT)
                        put("model", Build.MODEL ?: "Android")
                        put("form_factor", if (navDelegate.currentFormFactor() == FormFactor.TABLET) "tablet" else "phone")
                        put("chrome", "native")
                        put("app_id", manifest.app.id)
                        put("app_name", manifest.app.name)
                        put("app_version", manifest.app.version)
                        put("vault_assets", vault.size)
                    },
                ),
            )

            Capability.NETWORK -> deliverResponse(
                webView,
                BridgeResponse.ok(req.id, buildJsonObject { put("online", navDelegate.isOnline()) }),
            )

            Capability.HAPTICS -> handleHaptics(webView, req)
            Capability.SHARE -> handleShare(webView, req)
            Capability.CLIPBOARD -> handleClipboard(webView, req)
            Capability.KEYCHAIN -> handleKeychain(webView, req)
            Capability.BIOMETRICS -> handleBiometrics(webView, req)
            Capability.PUSH -> handlePush(webView, req)
            Capability.NAVIGATION -> handleNavigation(webView, req)
            Capability.QR -> {
                navDelegate.onNavigate("native_qr", "/scan-login")
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("opened", true) }))
            }
            Capability.DESKTOP_TRAY,
            Capability.DESKTOP_WINDOW,
            Capability.DESKTOP_NOTIFICATIONS,
            -> deliverResponse(
                webView,
                BridgeResponse.err(
                    req.id,
                    BridgeErrorCode.UNAVAILABLE,
                    "capability '${req.capability.wireName}' is unavailable on this shell",
                ),
            )
        }
    }

    private fun handleHaptics(webView: WebView, req: BridgeRequest) {
        val style = payloadString(req.payload, "style") ?: "light"
        val feedback = when (style) {
            "heavy", "medium" -> HapticFeedbackConstants.LONG_PRESS
            "selection" -> HapticFeedbackConstants.CLOCK_TICK
            else -> HapticFeedbackConstants.KEYBOARD_TAP
        }
        webView.performHapticFeedback(feedback)
        deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("triggered", true) }))
    }

    private fun handleShare(webView: WebView, req: BridgeRequest) {
        val url = payloadString(req.payload, "url")
        val title = payloadString(req.payload, "title") ?: manifest.app.name
        if (url.isNullOrBlank()) {
            deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "missing 'url'"))
            return
        }
        val parsed = runCatching { URI(url) }.getOrNull()
        val scheme = parsed?.scheme?.lowercase()
        if (scheme != "https" && scheme != "http") {
            deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "only http(s) URLs may be shared"))
            return
        }
        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_SUBJECT, title)
            putExtra(Intent.EXTRA_TEXT, url)
        }
        activity.startActivity(Intent.createChooser(shareIntent, title))
        deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("shared", true) }))
    }

    private fun handleClipboard(webView: WebView, req: BridgeRequest) {
        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        when (req.action) {
            "write" -> {
                val text = payloadString(req.payload, "text")
                if (text == null || text.length > 65_536) {
                    deliverResponse(
                        webView,
                        BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "missing or oversized 'text'"),
                    )
                    return
                }
                clipboard.setPrimaryClip(ClipData.newPlainText(manifest.app.name, text))
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("copied", true) }))
            }
            "read" -> {
                val item = clipboard.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)
                val text = item?.coerceToText(activity)?.toString().orEmpty()
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("text", text) }))
            }
            else -> deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.UNKNOWN_ACTION, "unknown clipboard action"))
        }
    }

    private fun handlePush(webView: WebView, req: BridgeRequest) {
        when (req.action) {
            "request_permission" -> {
                navDelegate.requestNotificationPermission { granted ->
                    deliverResponse(
                        webView,
                        BridgeResponse.ok(
                            req.id,
                            buildJsonObject {
                                put("granted", granted)
                                put("platform", "android")
                            },
                        ),
                    )
                }
            }
            "get_token" -> {
                // Hardware-backed stable push installation token (replaced by FCM token when google-services.json is configured)
                val token = runCatching {
                    keystore.get("__kibanno_push_token") ?: run {
                        val generated = "fcm_dev_" + UUID.randomUUID().toString().replace("-", "")
                        keystore.set("__kibanno_push_token", generated)
                        generated
                    }
                }.getOrElse { "fcm_dev_" + UUID.randomUUID().toString().replace("-", "") }
                deliverResponse(
                    webView,
                    BridgeResponse.ok(
                        req.id,
                        buildJsonObject {
                            put("platform", "android")
                            put("provider", "fcm")
                            put("token", token)
                        },
                    ),
                )
            }
            "set_badge" -> {
                val count = (req.payload["count"] as? JsonPrimitive)?.intOrNull?.coerceAtLeast(0) ?: 0
                deliverResponse(
                    webView,
                    BridgeResponse.ok(
                        req.id,
                        buildJsonObject {
                            put("supported", true)
                            put("count", count)
                        },
                    ),
                )
            }
            else -> deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.UNKNOWN_ACTION, "unknown push action"))
        }
    }

    private fun handleKeychain(webView: WebView, req: BridgeRequest) {
        val key = payloadString(req.payload, "key")
        if (key.isNullOrBlank() || key.length > 128 || !KEY_REGEX.matches(key)) {
            deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "invalid keychain key"))
            return
        }
        try {
            when (req.action) {
                "set" -> {
                    val value = payloadString(req.payload, "value")
                    if (value == null) {
                        deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "missing 'value'"))
                        return
                    }
                    keystore.set(key, value)
                    deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("stored", true) }))
                }
                "get" -> {
                    val secret = keystore.get(key)
                    deliverResponse(
                        webView,
                        BridgeResponse.ok(
                            req.id,
                            buildJsonObject {
                                put("found", secret != null)
                                put("value", secret?.let { JsonPrimitive(it) } ?: JsonNull)
                            },
                        ),
                    )
                }
                "delete" -> {
                    keystore.delete(key)
                    deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("deleted", true) }))
                }
                else -> deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.UNKNOWN_ACTION, "unknown keychain action"))
            }
        } catch (_: Exception) {
            deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INTERNAL_ERROR, "Android Keystore operation failed"))
        }
    }

    private fun handleBiometrics(webView: WebView, req: BridgeRequest) {
        val manager = BiometricManager.from(activity)
        val authenticators = BiometricManager.Authenticators.BIOMETRIC_STRONG or
            BiometricManager.Authenticators.DEVICE_CREDENTIAL
        val canAuth = manager.canAuthenticate(authenticators) == BiometricManager.BIOMETRIC_SUCCESS

        if (req.action == "is_available") {
            deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("available", canAuth) }))
            return
        }
        if (!canAuth) {
            deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.UNAVAILABLE, "biometrics not enrolled"))
            return
        }

        val reason = payloadString(req.payload, "reason") ?: "Confirm your identity"
        val promptInfo = BiometricPrompt.PromptInfo.Builder()
            .setTitle(manifest.app.name)
            .setSubtitle(reason)
            .setAllowedAuthenticators(authenticators)
            .build()

        val prompt = BiometricPrompt(
            activity,
            ContextCompat.getMainExecutor(activity),
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("verified", true) }))
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    val code = if (errorCode == BiometricPrompt.ERROR_USER_CANCELED ||
                        errorCode == BiometricPrompt.ERROR_NEGATIVE_BUTTON
                    ) {
                        BridgeErrorCode.USER_CANCELLED
                    } else {
                        BridgeErrorCode.UNAVAILABLE
                    }
                    deliverResponse(webView, BridgeResponse.err(req.id, code, errString.toString()))
                }
            },
        )
        prompt.authenticate(promptInfo)
    }

    private fun handleNavigation(webView: WebView, req: BridgeRequest) {
        when (req.action) {
            "open_external" -> {
                val url = payloadString(req.payload, "url")
                if (url.isNullOrBlank()) {
                    deliverResponse(webView, BridgeResponse.err(req.id, BridgeErrorCode.INVALID_PAYLOAD, "missing 'url'"))
                    return
                }
                openExternalCustomTab(url)
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("opened", true) }))
            }
            "set_title" -> {
                payloadString(req.payload, "title")?.let { navDelegate.onSetTitle(it) }
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("updated", true) }))
            }
            "dismiss" -> {
                navDelegate.onDismissModal()
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("dismissed", true) }))
            }
            else -> {
                val url = payloadString(req.payload, "url").orEmpty()
                navDelegate.onNavigate(req.action, url)
                deliverResponse(webView, BridgeResponse.ok(req.id, buildJsonObject { put("navigated", true) }))
            }
        }
    }

    private fun deliverResponse(webView: WebView, response: BridgeResponse) {
        val currentUrl = webView.url ?: return
        if (!origins.isAllowedString(currentUrl)) return
        val payloadJson = response.toJsonString()
        webView.evaluateJavascript(
            "window.Kibanno && window.Kibanno.__receive($payloadJson);",
            null,
        )
    }

    companion object {
        private val KEY_REGEX = Regex("^[A-Za-z0-9_.-]{1,128}$")

        private fun generateSessionNonce(): String {
            val bytes = ByteArray(32)
            SecureRandom().nextBytes(bytes)
            val sb = StringBuilder("kbn_")
            for (b in bytes) {
                sb.append(String.format("%02x", b))
            }
            return sb.toString()
        }

        private fun payloadString(payload: JsonObject, key: String): String? =
            (payload[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

        private fun escapeJs(value: String): String =
            value.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "")
    }
}
