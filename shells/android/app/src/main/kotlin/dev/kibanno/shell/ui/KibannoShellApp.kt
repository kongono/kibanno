package dev.kibanno.shell.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Explore
import androidx.compose.material.icons.filled.Gavel
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.WifiOff
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.window.core.layout.WindowWidthSizeClass
import dev.kibanno.protocol.AssetVault
import dev.kibanno.protocol.FormFactor
import dev.kibanno.protocol.KibannoManifest
import dev.kibanno.protocol.OriginPolicy
import dev.kibanno.protocol.Presentation
import dev.kibanno.protocol.RouteResolver
import dev.kibanno.shell.bridge.AndroidBridgeController
import dev.kibanno.shell.webview.KibannoPooledWebViewHost
import dev.kibanno.shell.webview.KibannoWebView

private val KibannoDarkPalette = darkColorScheme(
    primary = Color(0xFF6366F1),
    secondary = Color(0xFF06B6D4),
    background = Color(0xFF0B1020),
    surface = Color(0xFF12182B),
    surfaceVariant = Color(0xFF1A223A),
    onBackground = Color(0xFFEEF2FF),
    onSurface = Color(0xFFEEF2FF),
)

data class BridgeNavEvent(
    val seq: Int,
    val action: String,
    val url: String,
)

data class ShellUiState(
    val activeTabIndex: Int = 0,
    val detailUrl: String? = null,
    val detailTitle: String? = null,
    val modalUrl: String? = null,
    val modalTitle: String? = null,
    val nativeScreenName: String? = null,
    val isLoading: Boolean = false,
    val hasOfflineError: Boolean = false,
)

/**
 * Adaptive Material 3 Compose shell with 0 ms per-tab persistent WebView pool:
 *  - Phone (Compact width): Bottom Navigation Bar + 0 ms instant tab switching + stack + ModalBottomSheet.
 *  - Tablet (Medium/Expanded width): Navigation Rail + Master-Detail Split View.
 *  - Native system Back gesture, wired `navigation.dismiss` + parent refresh, live CameraX QR escape hatch,
 *    and zero-flash Offline Banner.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun KibannoShellApp(
    manifest: KibannoManifest,
    origins: OriginPolicy,
    resolver: RouteResolver,
    vault: AssetVault,
    bridge: AndroidBridgeController,
    isOnline: Boolean,
    deepLinkUrl: String?,
    onFormFactorChanged: (FormFactor) -> Unit,
    dismissModalToken: Int = 0,
    bridgeTitle: String? = null,
    bridgeNavEvent: BridgeNavEvent? = null,
    nativeScreens: NativeScreenRegistry = remember { NativeScreenRegistry() },
) {
    val windowSizeClass = currentWindowAdaptiveInfo().windowSizeClass
    val isTablet = windowSizeClass.windowWidthSizeClass != WindowWidthSizeClass.COMPACT
    val formFactor = if (isTablet) FormFactor.TABLET else FormFactor.PHONE
    onFormFactorChanged(formFactor)

    val startUri = remember(manifest) { manifest.resolvedStartUrl() }
    val tabs = remember(manifest) { manifest.navigation.tabs }
    fun resolveTabUrl(path: String): String = startUri.resolve(path).toString()

    // Per-tab persistent URL, title, back-stack & reload state (keeps every tab warm at 0 ms!)
    val tabUrls = remember(manifest) {
        mutableStateMapOf<String, String>().apply {
            tabs.forEach { tab -> put(tab.id, resolveTabUrl(tab.path)) }
            if (isEmpty()) put("main", startUri.toString())
        }
    }
    val tabTitles = remember(manifest) {
        mutableStateMapOf<String, String>().apply {
            tabs.forEach { tab -> put(tab.id, tab.label) }
            if (isEmpty()) put("main", manifest.app.name)
        }
    }
    val tabReloadTokens = remember(manifest) {
        mutableStateMapOf<String, Int>()
    }
    val tabBackStacks = remember(manifest) {
        LinkedHashMap<String, MutableList<String>>().apply {
            tabs.forEach { tab -> put(tab.id, mutableStateListOf()) }
            if (isEmpty()) put("main", mutableStateListOf())
        }
    }

    var ui by remember(manifest) { mutableStateOf(ShellUiState()) }
    var detailReloadToken by remember { mutableIntStateOf(0) }
    var scrollToTopToken by remember { mutableIntStateOf(0) }

    val activeTab = tabs.getOrNull(ui.activeTabIndex)
    val activeTabId = activeTab?.id ?: "main"
    val activeBackStack = tabBackStacks.getOrPut(activeTabId) { mutableStateListOf() }
    val activeUrl = tabUrls[activeTabId] ?: startUri.toString()
    val activeTitle = tabTitles[activeTabId] ?: (activeTab?.label ?: manifest.app.name)
    val activeReloadToken = tabReloadTokens[activeTabId] ?: 0

    fun bumpActiveReload() {
        tabReloadTokens[activeTabId] = (tabReloadTokens[activeTabId] ?: 0) + 1
        detailReloadToken += 1
    }

    fun navigateInActiveTab(target: String, resolved: dev.kibanno.protocol.ResolvedRoute): Boolean {
        return handleIntercept(
            target = target,
            presentation = resolved.presentation,
            title = resolved.title,
            nativeScreen = resolved.nativeScreen,
            isTablet = isTablet,
            currentUrl = activeUrl,
            backStack = activeBackStack,
            current = ui,
            onPrimaryUrl = { nextUrl, nextTitle ->
                tabUrls[activeTabId] = nextUrl
                if (!nextTitle.isNullOrBlank()) tabTitles[activeTabId] = nextTitle
            },
            onUpdate = { ui = it },
        )
    }

    // Handle external deep links / push notification tap URLs
    LaunchedEffect(deepLinkUrl) {
        val incoming = deepLinkUrl ?: return@LaunchedEffect
        if (origins.isAllowedString(incoming)) {
            val resolved = resolver.resolveString(incoming, formFactor)
            if (!navigateInActiveTab(incoming, resolved)) {
                tabUrls[activeTabId] = incoming
            }
        }
    }

    LaunchedEffect(dismissModalToken) {
        if (dismissModalToken > 0 && (ui.modalUrl != null || ui.nativeScreenName != null)) {
            ui = ui.copy(modalUrl = null, modalTitle = null, nativeScreenName = null)
            bumpActiveReload()
        }
    }

    LaunchedEffect(bridgeTitle) {
        if (!bridgeTitle.isNullOrBlank()) {
            tabTitles[activeTabId] = bridgeTitle
        }
    }

    LaunchedEffect(bridgeNavEvent?.seq) {
        val evt = bridgeNavEvent ?: return@LaunchedEffect
        val resolved = resolver.resolveString(evt.url, formFactor)
        if (resolved.presentation == Presentation.EXTERNAL) {
            bridge.openExternalCustomTab(evt.url)
        } else {
            navigateInActiveTab(evt.url, resolved)
        }
    }

    val canNavigateBack = ui.modalUrl != null ||
        ui.nativeScreenName != null ||
        (isTablet && ui.detailUrl != null) ||
        activeBackStack.isNotEmpty()

    BackHandler(enabled = canNavigateBack) {
        when {
            ui.modalUrl != null -> ui = ui.copy(modalUrl = null, modalTitle = null)
            ui.nativeScreenName != null -> ui = ui.copy(nativeScreenName = null)
            isTablet && ui.detailUrl != null -> ui = ui.copy(detailUrl = null, detailTitle = null)
            activeBackStack.isNotEmpty() -> {
                val prev = activeBackStack.removeAt(activeBackStack.lastIndex)
                tabUrls[activeTabId] = prev
            }
        }
    }

    MaterialTheme(colorScheme = KibannoDarkPalette) {
        NavigationSuiteScaffold(
            navigationSuiteItems = {
                tabs.forEachIndexed { idx, tab ->
                    item(
                        selected = ui.activeTabIndex == idx && ui.nativeScreenName == null,
                        onClick = {
                            if (ui.activeTabIndex == idx && ui.nativeScreenName == null) {
                                // Tapping already-active tab pops to tab root or smoothly scrolls to top
                                val stack = tabBackStacks[tab.id]
                                val rootUrl = resolveTabUrl(tab.path)
                                if (stack != null && stack.isNotEmpty()) {
                                    stack.clear()
                                    tabUrls[tab.id] = rootUrl
                                    tabTitles[tab.id] = tab.label
                                } else {
                                    scrollToTopToken += 1
                                }
                            } else {
                                // 0 ms instant switch to already-warm pooled WebView (zero reload!)
                                ui = ui.copy(
                                    activeTabIndex = idx,
                                    detailUrl = null,
                                    modalUrl = null,
                                    nativeScreenName = null,
                                    hasOfflineError = false,
                                )
                            }
                        },
                        icon = { Icon(iconForName(tab.icon), contentDescription = tab.label) },
                        label = { Text(tab.label) },
                    )
                }
            },
        ) {
            Scaffold(
                topBar = {
                    Column {
                        TopAppBar(
                            title = { Text(activeTitle, maxLines = 1) },
                            colors = TopAppBarDefaults.topAppBarColors(
                                containerColor = MaterialTheme.colorScheme.surface,
                            ),
                            navigationIcon = {
                                if (activeBackStack.isNotEmpty() || ui.nativeScreenName != null) {
                                    IconButton(
                                        onClick = {
                                            if (ui.nativeScreenName != null) {
                                                ui = ui.copy(nativeScreenName = null)
                                            } else if (activeBackStack.isNotEmpty()) {
                                                val prev = activeBackStack.removeAt(activeBackStack.lastIndex)
                                                tabUrls[activeTabId] = prev
                                            }
                                        },
                                    ) {
                                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                                    }
                                }
                            },
                            actions = {
                                IconButton(onClick = { bumpActiveReload() }) {
                                    Icon(Icons.Default.Refresh, contentDescription = "Reload")
                                }
                            },
                        )
                        if (ui.isLoading) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth().height(2.dp))
                        }
                        if (!isOnline) {
                            OfflineBanner(onRetry = { bumpActiveReload() })
                        }
                    }
                },
            ) { innerPadding ->
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding)
                        .background(MaterialTheme.colorScheme.background),
                ) {
                    // Always keep the pooled WebView host composed so tab WebViews stay warm in memory!
                    val showSplitDetail = isTablet && ui.detailUrl != null
                    Row(modifier = Modifier.fillMaxSize()) {
                        Box(
                            modifier = Modifier
                                .weight(if (showSplitDetail) 0.46f else 1f)
                                .fillMaxHeight(),
                        ) {
                            PullToRefreshBox(
                                isRefreshing = ui.isLoading,
                                onRefresh = { bumpActiveReload() },
                                modifier = Modifier.fillMaxSize(),
                            ) {
                                KibannoPooledWebViewHost(
                                    activeTabId = activeTabId,
                                    activeUrl = activeUrl,
                                    activeReloadToken = activeReloadToken,
                                    scrollToTopToken = scrollToTopToken,
                                    formFactor = formFactor,
                                    bridge = bridge,
                                    origins = origins,
                                    resolver = resolver,
                                    vault = vault,
                                    onRouteIntercepted = { target, resolved ->
                                        navigateInActiveTab(target, resolved)
                                    },
                                    onTitleChanged = { tabId, title -> tabTitles[tabId] = title },
                                    onLoadingChanged = { tabId, loading ->
                                        if (tabId == activeTabId) ui = ui.copy(isLoading = loading)
                                    },
                                    onOfflineError = { tabId, offline ->
                                        if (tabId == activeTabId) ui = ui.copy(hasOfflineError = offline)
                                    },
                                )
                            }
                        }

                        if (showSplitDetail) {
                            VerticalDivider()
                            Column(modifier = Modifier.weight(0.54f).fillMaxHeight()) {
                                Surface(color = MaterialTheme.colorScheme.surfaceVariant) {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(horizontal = 12.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text(
                                            text = ui.detailTitle ?: "Detail",
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                        IconButton(onClick = { ui = ui.copy(detailUrl = null) }) {
                                            Icon(Icons.Default.Close, contentDescription = "Close Detail")
                                        }
                                    }
                                }
                                HorizontalDivider()
                                KibannoWebView(
                                    url = ui.detailUrl!!,
                                    formFactor = formFactor,
                                    bridge = bridge,
                                    origins = origins,
                                    resolver = resolver,
                                    vault = vault,
                                    reloadToken = detailReloadToken,
                                    onRouteIntercepted = { target, resolved ->
                                        navigateInActiveTab(target, resolved)
                                    },
                                    onTitleChanged = { ui = ui.copy(detailTitle = it) },
                                    onLoadingChanged = {},
                                    onOfflineError = {},
                                )
                            }
                        }
                    }

                    // Overlay pure-native escape hatch screen (without destroying pooled WebViews underneath!)
                    if (ui.nativeScreenName != null) {
                        Surface(
                            color = MaterialTheme.colorScheme.background,
                            modifier = Modifier.fillMaxSize(),
                        ) {
                            nativeScreens.Render(
                                NativeScreenContext(
                                    screenName = ui.nativeScreenName!!,
                                    routeUrl = activeUrl,
                                    origins = origins,
                                    onNavigate = { target ->
                                        ui = ui.copy(nativeScreenName = null)
                                        tabUrls[activeTabId] = target
                                    },
                                    onClose = { ui = ui.copy(nativeScreenName = null) },
                                ),
                            )
                        }
                    } else if (ui.hasOfflineError) {
                        Surface(
                            color = MaterialTheme.colorScheme.background,
                            modifier = Modifier.fillMaxSize(),
                        ) {
                            OfflineRecoveryCard(onRetry = {
                                ui = ui.copy(hasOfflineError = false)
                                bumpActiveReload()
                            })
                        }
                    }

                    // Native ModalBottomSheet for `sheet` / `modal` routes
                    val modalUrl = ui.modalUrl
                    if (modalUrl != null) {
                        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
                        ModalBottomSheet(
                            onDismissRequest = { ui = ui.copy(modalUrl = null, modalTitle = null) },
                            sheetState = sheetState,
                            containerColor = MaterialTheme.colorScheme.surface,
                        ) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(540.dp),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = ui.modalTitle ?: manifest.app.name,
                                        style = MaterialTheme.typography.titleMedium,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    IconButton(onClick = { ui = ui.copy(modalUrl = null, modalTitle = null) }) {
                                        Icon(Icons.Default.Close, contentDescription = "Close Sheet")
                                    }
                                }
                                HorizontalDivider()
                                KibannoWebView(
                                    url = modalUrl,
                                    formFactor = formFactor,
                                    bridge = bridge,
                                    origins = origins,
                                    resolver = resolver,
                                    vault = vault,
                                    reloadToken = 0,
                                    onRouteIntercepted = { _, _ -> false },
                                    onTitleChanged = {},
                                    onLoadingChanged = {},
                                    onOfflineError = {},
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun handleIntercept(
    target: String,
    presentation: Presentation,
    title: String?,
    nativeScreen: String?,
    isTablet: Boolean,
    currentUrl: String,
    backStack: MutableList<String>,
    current: ShellUiState,
    onPrimaryUrl: (String, String?) -> Unit,
    onUpdate: (ShellUiState) -> Unit,
): Boolean = when (presentation) {
    Presentation.NATIVE -> {
        onUpdate(current.copy(nativeScreenName = nativeScreen ?: "NativeScreen"))
        true
    }
    Presentation.SHEET, Presentation.MODAL -> {
        onUpdate(current.copy(modalUrl = target, modalTitle = title))
        true
    }
    Presentation.DETAIL -> {
        if (isTablet) {
            onUpdate(current.copy(detailUrl = target, detailTitle = title))
            true
        } else {
            backStack.add(currentUrl)
            onPrimaryUrl(target, title)
            true
        }
    }
    Presentation.PUSH -> {
        if (target != currentUrl) {
            backStack.add(currentUrl)
            onPrimaryUrl(target, title)
            true
        } else {
            false
        }
    }
    Presentation.REPLACE -> {
        onPrimaryUrl(target, title)
        true
    }
    Presentation.WINDOW, Presentation.EXTERNAL -> false
}

@Composable
private fun OfflineBanner(onRetry: () -> Unit) {
    Surface(color = Color(0xFF7F1D1D), modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Default.WifiOff, contentDescription = null, tint = Color.White)
                Spacer(Modifier.width(8.dp))
                Text("Offline — reconnecting automatically", color = Color.White, style = MaterialTheme.typography.bodySmall)
            }
            Button(onClick = onRetry) { Text("Retry") }
        }
    }
}

@Composable
private fun OfflineRecoveryCard(onRetry: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(Icons.Default.WifiOff, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.height(12.dp))
        Text("Cannot reach application server", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(6.dp))
        Text(
            "Check your network connection or verify your local Kongono server is running.",
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(16.dp))
        Button(onClick = onRetry) { Text("Try Again") }
    }
}

private fun iconForName(name: String): ImageVector = when (name.lowercase()) {
    "gavel", "auctions" -> Icons.Default.Gavel
    "bookmark", "watchlist" -> Icons.Default.Bookmark
    "bell", "activity" -> Icons.Default.Notifications
    "user", "account" -> Icons.Default.Person
    "settings" -> Icons.Default.Settings
    "home" -> Icons.Default.Home
    else -> Icons.Default.Explore
}
