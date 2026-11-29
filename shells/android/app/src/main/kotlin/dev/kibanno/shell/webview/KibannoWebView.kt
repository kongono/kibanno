package dev.kibanno.shell.webview

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.view.View
import android.view.ViewGroup
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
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
 * Per-tab persistent WebView pool giving 0 ms instant tab switching and scroll/form preservation.
 *
 * Each visited tab keeps its own warm `WebView` inside a single `FrameLayout`; switching tabs
 * simply toggles `View.VISIBLE` / `View.GONE` without reloading HTML or losing scroll state.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun KibannoPooledWebViewHost(
    activeTabId: String,
    activeUrl: String,
    activeReloadToken: Int,
    scrollToTopToken: Int,
    formFactor: FormFactor,
    bridge: AndroidBridgeController,
    origins: OriginPolicy,
    resolver: RouteResolver,
    vault: AssetVault,
    onRouteIntercepted: (String, ResolvedRoute) -> Boolean,
    onTitleChanged: (String, String) -> Unit,
    onLoadingChanged: (String, Boolean) -> Unit,
    onOfflineError: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val headers = remember(formFactor) { buildKibannoHeaders(formFactor) }
    val container = remember {
        FrameLayout(context).apply {
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            setBackgroundColor(0xFF0B1020.toInt())
        }
    }
    val pool = remember { LinkedHashMap<String, WebView>() }
    val scrollTokens = remember { LinkedHashMap<String, Int>() }

    DisposableEffect(container) {
        onDispose {
            pool.values.forEach { wv ->
                wv.stopLoading()
                wv.destroy()
            }
            pool.clear()
            container.removeAllViews()
        }
    }

    AndroidView(
        modifier = modifier.fillMaxSize(),
        factory = { container },
        update = { host ->
            val activeView = pool.getOrPut(activeTabId) {
                createConfiguredWebView(context, bridge).also { created ->
                    host.addView(
                        created,
                        FrameLayout.LayoutParams(
                            FrameLayout.LayoutParams.MATCH_PARENT,
                            FrameLayout.LayoutParams.MATCH_PARENT,
                        ),
                    )
                }
            }

            // Toggle visibility across pooled tabs in <1 ms (preserves scroll, DOM & GPU textures)
            for ((tabId, wv) in pool) {
                val shouldShow = tabId == activeTabId
                val desiredVis = if (shouldShow) View.VISIBLE else View.GONE
                if (wv.visibility != desiredVis) {
                    wv.visibility = desiredVis
                }
            }

            activeView.webViewClient = buildKibannoWebViewClient(
                formFactor = formFactor,
                bridge = bridge,
                origins = origins,
                resolver = resolver,
                vault = vault,
                onRouteIntercepted = onRouteIntercepted,
                onTitleChanged = { title -> onTitleChanged(activeTabId, title) },
                onLoadingChanged = { loading -> onLoadingChanged(activeTabId, loading) },
                onOfflineError = { offline -> onOfflineError(activeTabId, offline) },
            )

            val expectedTag = "$activeUrl#$activeReloadToken"
            if (activeView.tag != expectedTag) {
                activeView.tag = expectedTag
                if (origins.isAllowedString(activeUrl)) {
                    activeView.loadUrl(activeUrl, headers)
                }
            }

            if (scrollToTopToken > 0 && scrollTokens[activeTabId] != scrollToTopToken) {
                scrollTokens[activeTabId] = scrollToTopToken
                activeView.evaluateJavascript("window.scrollTo({top:0,behavior:'smooth'});", null)
            }
        },
    )
}

/**
 * Single zero-flash, zero-trust Android WebView host used for Tablet Detail panes and ModalBottomSheets.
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
    val headers = remember(formFactor) { buildKibannoHeaders(formFactor) }
    val webView = remember { createConfiguredWebView(context, bridge) }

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
            view.webViewClient = buildKibannoWebViewClient(
                formFactor = formFactor,
                bridge = bridge,
                origins = origins,
                resolver = resolver,
                vault = vault,
                onRouteIntercepted = onRouteIntercepted,
                onTitleChanged = onTitleChanged,
                onLoadingChanged = onLoadingChanged,
                onOfflineError = onOfflineError,
            )

            if (view.tag != "$url#$reloadToken") {
                view.tag = "$url#$reloadToken"
                if (origins.isAllowedString(url)) {
                    view.loadUrl(url, headers)
                }
            }
        },
    )
}

private fun buildKibannoHeaders(formFactor: FormFactor): Map<String, String> = mapOf(
    "X-Kibanno-Platform" to "android",
    "X-Kibanno-Form-Factor" to if (formFactor == FormFactor.TABLET) "tablet" else "phone",
    "X-Kibanno-Chrome" to "native",
)

@SuppressLint("SetJavaScriptEnabled")
private fun createConfiguredWebView(
    context: Context,
    bridge: AndroidBridgeController,
): WebView = WebView(context).apply {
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

private fun buildKibannoWebViewClient(
    formFactor: FormFactor,
    bridge: AndroidBridgeController,
    origins: OriginPolicy,
    resolver: RouteResolver,
    vault: AssetVault,
    onRouteIntercepted: (String, ResolvedRoute) -> Boolean,
    onTitleChanged: (String) -> Unit,
    onLoadingChanged: (Boolean) -> Unit,
    onOfflineError: (Boolean) -> Unit,
): WebViewClient = object : WebViewClient() {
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
