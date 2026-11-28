package dev.kibanno.shell.webview

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import dev.kibanno.protocol.AssetVault
import dev.kibanno.protocol.FormFactor
import dev.kibanno.protocol.OriginPolicy
import dev.kibanno.protocol.Presentation
import dev.kibanno.protocol.ResolvedRoute
import dev.kibanno.protocol.RouteResolver
import dev.kibanno.shell.bridge.AndroidBridgeController
import java.io.ByteArrayInputStream

/**
 * Zero-flash, zero-trust Android WebView host:
 *  - Serves SHA-384 verified assets from `AssetVault` at 0 ms via `shouldInterceptRequest`.
 *  - Intercepts every top-level navigation through `RouteResolver` (external/unpinned -> Custom Tabs).
 *  - Injects Kibanno platform hints + zero-trust session nonce ONLY on pinned origins.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun KibannoWebView(
    url: String,
    formFactor: FormFactor,
    bridge: AndroidBridgeController,
    origins: OriginPolicy,
    resolver: RouteResolver,
    vault: AssetVault,
    reloadToken: Int,
    onRouteIntercepted: (String, ResolvedRoute) -> Boolean,
    onTitleChanged: (String) -> Unit,
    onLoadingChanged: (Boolean) -> Unit,
    onOfflineError: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val headers = remember(formFactor) {
        mapOf(
            "X-Kibanno-Platform" to "android",
            "X-Kibanno-Form-Factor" to if (formFactor == FormFactor.TABLET) "tablet" else "phone",
            "X-Kibanno-Chrome" to "native",
        )
    }

    val webView = remember {
        WebView(context).apply {
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                allowFileAccess = false
                allowContentAccess = false
                mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                setSupportZoom(false)
                builtInZoomControls = false
                displayZoomControls = false
                mediaPlaybackRequiresUserGesture = true
                userAgentString = "$userAgentString Kibanno/1.0 (Android)"
            }
            setBackgroundColor(0xFF0B1020.toInt())
            bridge.attachToWebView(this)
        }
    }

    DisposableEffect(webView) {
        onDispose {
            webView.stopLoading()
            webView.destroy()
        }
    }

    AndroidView(
        modifier = modifier.fillMaxSize(),
        factory = { webView },
        update = { view ->
            view.webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    v: WebView,
                    request: WebResourceRequest,
                ): WebResourceResponse? {
                    val reqUrl = request.url?.toString() ?: return null
                    if (!origins.isAllowedString(reqUrl)) return null
                    val path = request.url.path ?: return null
                    val cached = vault.get(path) ?: return null
                    val mime = cached.contentType.substringBefore(';').trim()
                    val charset = if (cached.contentType.contains("charset=", ignoreCase = true)) {
                        cached.contentType.substringAfter("charset=").trim()
                    } else {
                        "utf-8"
                    }
                    return WebResourceResponse(
                        mime,
                        charset,
                        200,
                        "OK",
                        mapOf(
                            "Cache-Control" to "public, max-age=31536000, immutable",
                            "X-Content-Type-Options" to "nosniff",
                            "X-Kibanno-Vault" to "hit",
                        ),
                        ByteArrayInputStream(cached.bytes),
                    )
                }

                override fun shouldOverrideUrlLoading(
                    v: WebView,
                    request: WebResourceRequest,
                ): Boolean {
                    val target = request.url?.toString() ?: return true
                    val resolved = resolver.resolveString(target, formFactor)
                    if (resolved.presentation == Presentation.EXTERNAL) {
                        bridge.openExternalCustomTab(target)
                        return true
                    }
                    return onRouteIntercepted(target, resolved)
                }

                override fun onPageStarted(v: WebView, pageUrl: String?, favicon: Bitmap?) {
                    onOfflineError(false)
                    onLoadingChanged(true)
                    if (pageUrl != null && origins.isAllowedString(pageUrl)) {
                        v.evaluateJavascript(bridge.buildEnvInjectionScript(formFactor), null)
                    }
                }

                override fun onPageFinished(v: WebView, pageUrl: String?) {
                    onLoadingChanged(false)
                    if (pageUrl != null && origins.isAllowedString(pageUrl)) {
                        v.evaluateJavascript(bridge.buildEnvInjectionScript(formFactor), null)
                    }
                    v.title?.takeIf { it.isNotBlank() }?.let(onTitleChanged)
                }

                override fun onReceivedError(
                    v: WebView,
                    request: WebResourceRequest,
                    error: WebResourceError,
                ) {
                    if (request.isForMainFrame) {
                        onLoadingChanged(false)
                        onOfflineError(true)
                    }
                }
            }

            if (view.tag != "$url#$reloadToken") {
                view.tag = "$url#$reloadToken"
                if (origins.isAllowedString(url)) {
                    view.loadUrl(url, headers)
                }
            }
        },
    )
}
