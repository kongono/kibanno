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
    val primaryUrl: String,
    val detailUrl: String? = null,
    val detailTitle: String? = null,
    val modalUrl: String? = null,
    val modalTitle: String? = null,
    val nativeScreenName: String? = null,
    val title: String,
    val isLoading: Boolean = false,
    val hasOfflineError: Boolean = false,
)

/**
 * Adaptive Material 3 Compose shell:
 *  - Phone (Compact width): Native Bottom Navigation Bar + stack + ModalBottomSheet + PullToRefresh.
 *  - Tablet (Medium/Expanded width): Automatic Navigation Rail/Drawer + Master-Detail Split View.
 *  - Native system Back gesture support, wired bridge `navigation.dismiss` + parent refresh,
 *    pure-native screen escape hatch (`NativeScreenRegistry`), and zero-flash Offline Banner.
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

    val startUrl = remember(manifest) { manifest.resolvedStartUrl().toString() }
    val backStack = remember { mutableStateListOf<String>() }
    var reloadToken by remember { mutableIntStateOf(0) }

    var ui by remember(startUrl, deepLinkUrl) {
        val initial = if (deepLinkUrl != null && origins.isAllowedString(deepLinkUrl)) {
            deepLinkUrl
        } else {
            startUrl
        }
        mutableStateOf(
            ShellUiState(
                primaryUrl = initial,
                title = manifest.app.name,
            ),
        )
    }

    LaunchedEffect(dismissModalToken) {
        if (dismissModalToken > 0 && (ui.modalUrl != null || ui.nativeScreenName != null)) {
            ui = ui.copy(modalUrl = null, modalTitle = null, nativeScreenName = null)
            reloadToken += 1
        }
    }

    LaunchedEffect(bridgeTitle) {
        if (!bridgeTitle.isNullOrBlank()) {
            ui = ui.copy(title = bridgeTitle)
        }
    }

    LaunchedEffect(bridgeNavEvent?.seq) {
        val evt = bridgeNavEvent ?: return@LaunchedEffect
        val resolved = resolver.resolveString(evt.url, formFactor)
        if (resolved.presentation == Presentation.EXTERNAL) {
            bridge.openExternalCustomTab(evt.url)
        } else {
            handleIntercept(
                target = evt.url,
                presentation = resolved.presentation,
                title = resolved.title,
                nativeScreen = resolved.nativeScreen,
                isTablet = isTablet,
                backStack = backStack,
                current = ui,
                onUpdate = { ui = it },
            )
        }
    }

    val canNavigateBack = ui.modalUrl != null ||
        ui.nativeScreenName != null ||
        (isTablet && ui.detailUrl != null) ||
        backStack.isNotEmpty()

    BackHandler(enabled = canNavigateBack) {
        when {
            ui.modalUrl != null -> ui = ui.copy(modalUrl = null, modalTitle = null)
            ui.nativeScreenName != null -> ui = ui.copy(nativeScreenName = null)
            isTablet && ui.detailUrl != null -> ui = ui.copy(detailUrl = null, detailTitle = null)
            backStack.isNotEmpty() -> {
                val prev = backStack.removeAt(backStack.lastIndex)
                ui = ui.copy(primaryUrl = prev)
            }
        }
    }

    fun resolveTabUrl(path: String): String =
        manifest.resolvedStartUrl().resolve(path).toString()

    MaterialTheme(colorScheme = KibannoDarkPalette) {
        NavigationSuiteScaffold(
            navigationSuiteItems = {
                manifest.navigation.tabs.forEachIndexed { idx, tab ->
                    item(
                        selected = ui.activeTabIndex == idx && ui.nativeScreenName == null,
                        onClick = {
                            backStack.clear()
                            ui = ui.copy(
                                activeTabIndex = idx,
                                primaryUrl = resolveTabUrl(tab.path),
                                detailUrl = null,
                                modalUrl = null,
                                nativeScreenName = null,
                                title = tab.label,
                            )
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
                            title = { Text(ui.title, maxLines = 1) },
                            colors = TopAppBarDefaults.topAppBarColors(
                                containerColor = MaterialTheme.colorScheme.surface,
                            ),
                            navigationIcon = {
                                if (backStack.isNotEmpty() || ui.nativeScreenName != null) {
                                    IconButton(
                                        onClick = {
                                            if (ui.nativeScreenName != null) {
                                                ui = ui.copy(nativeScreenName = null)
                                            } else if (backStack.isNotEmpty()) {
                                                val prev = backStack.removeAt(backStack.lastIndex)
                                                ui = ui.copy(primaryUrl = prev)
                                            }
                                        },
                                    ) {
                                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                                    }
                                }
                            },
                            actions = {
                                IconButton(onClick = { reloadToken++ }) {
                                    Icon(Icons.Default.Refresh, contentDescription = "Reload")
                                }
                            },
                        )
                        if (ui.isLoading) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth().height(2.dp))
                        }
                        if (!isOnline) {
                            OfflineBanner(onRetry = { reloadToken++ })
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
                    when {
                        ui.nativeScreenName != null -> {
                            nativeScreens.Render(
                                NativeScreenContext(
                                    screenName = ui.nativeScreenName!!,
                                    routeUrl = ui.primaryUrl,
                                    origins = origins,
                                    onNavigate = { target ->
                                        ui = ui.copy(nativeScreenName = null, primaryUrl = target)
                                    },
                                    onClose = { ui = ui.copy(nativeScreenName = null) },
                                ),
                            )
                        }

                        ui.hasOfflineError -> {
                            OfflineRecoveryCard(onRetry = {
                                ui = ui.copy(hasOfflineError = false)
                                reloadToken++
                            })
                        }

                        isTablet && ui.detailUrl != null -> {
                            // True Tablet Master-Detail Split View
                            Row(modifier = Modifier.fillMaxSize()) {
                                Box(modifier = Modifier.weight(0.46f).fillMaxHeight()) {
                                    KibannoWebView(
                                        url = ui.primaryUrl,
                                        formFactor = formFactor,
                                        bridge = bridge,
                                        origins = origins,
                                        resolver = resolver,
                                        vault = vault,
                                        reloadToken = reloadToken,
                                        onRouteIntercepted = { target, resolved ->
                                            handleIntercept(
                                                target = target,
                                                presentation = resolved.presentation,
                                                title = resolved.title,
                                                nativeScreen = resolved.nativeScreen,
                                                isTablet = true,
                                                backStack = backStack,
                                                current = ui,
                                                onUpdate = { ui = it },
                                            )
                                        },
                                        onTitleChanged = { ui = ui.copy(title = it) },
                                        onLoadingChanged = { ui = ui.copy(isLoading = it) },
                                        onOfflineError = { ui = ui.copy(hasOfflineError = it) },
                                    )
                                }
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
                                        reloadToken = reloadToken,
                                        onRouteIntercepted = { target, resolved ->
                                            handleIntercept(
                                                target = target,
                                                presentation = resolved.presentation,
                                                title = resolved.title,
                                                nativeScreen = resolved.nativeScreen,
                                                isTablet = true,
                                                backStack = backStack,
                                                current = ui,
                                                onUpdate = { ui = it },
                                            )
                                        },
                                        onTitleChanged = { ui = ui.copy(detailTitle = it) },
                                        onLoadingChanged = {},
                                        onOfflineError = {},
                                    )
                                }
                            }
                        }

                        else -> {
                            PullToRefreshBox(
                                isRefreshing = ui.isLoading,
                                onRefresh = { reloadToken++ },
                                modifier = Modifier.fillMaxSize(),
                            ) {
                                KibannoWebView(
                                    url = ui.primaryUrl,
                                    formFactor = formFactor,
                                    bridge = bridge,
                                    origins = origins,
                                    resolver = resolver,
                                    vault = vault,
                                    reloadToken = reloadToken,
                                    onRouteIntercepted = { target, resolved ->
                                        handleIntercept(
                                            target = target,
                                            presentation = resolved.presentation,
                                            title = resolved.title,
                                            nativeScreen = resolved.nativeScreen,
                                            isTablet = isTablet,
                                            backStack = backStack,
                                            current = ui,
                                            onUpdate = { ui = it },
                                        )
                                    },
                                    onTitleChanged = { ui = ui.copy(title = it) },
                                    onLoadingChanged = { ui = ui.copy(isLoading = it) },
                                    onOfflineError = { ui = ui.copy(hasOfflineError = it) },
                                )
                            }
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
    backStack: MutableList<String>,
    current: ShellUiState,
    onUpdate: (ShellUiState) -> Unit,
): Boolean = when (presentation) {
    Presentation.NATIVE -> {
        onUpdate(current.copy(nativeScreenName = nativeScreen ?: "NativeScreen", title = title ?: current.title))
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
            backStack.add(current.primaryUrl)
            onUpdate(current.copy(primaryUrl = target, title = title ?: current.title))
            true
        }
    }
    Presentation.PUSH -> {
        if (target != current.primaryUrl) {
            backStack.add(current.primaryUrl)
            onUpdate(current.copy(primaryUrl = target, title = title ?: current.title))
            true
        } else {
            false
        }
    }
    Presentation.REPLACE -> {
        onUpdate(current.copy(primaryUrl = target, title = title ?: current.title))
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
