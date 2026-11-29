package dev.kibanno.shell

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import dev.kibanno.protocol.AssetVault
import dev.kibanno.protocol.FormFactor
import dev.kibanno.protocol.KibannoManifest
import dev.kibanno.protocol.OriginPolicy
import dev.kibanno.protocol.RouteResolver
import dev.kibanno.shell.bridge.AndroidBridgeController
import dev.kibanno.shell.bridge.BridgeNavigationDelegate
import dev.kibanno.shell.ui.BridgeNavEvent
import dev.kibanno.shell.ui.KibannoShellApp

/**
 * Single-activity Jetpack Compose entrypoint for Kibanno Android (Phone & Tablet).
 */
class MainActivity : FragmentActivity() {
    private var isOnline by mutableStateOf(true)
    private var deepLinkUrl by mutableStateOf<String?>(null)
    private var dismissModalToken by mutableIntStateOf(0)
    private var bridgeTitle by mutableStateOf<String?>(null)
    private var bridgeNavEvent by mutableStateOf<BridgeNavEvent?>(null)
    private var bridgeNavSeq = 0
    private var activeFormFactor: FormFactor = FormFactor.PHONE
    private var pendingNotificationCallback: ((Boolean) -> Unit)? = null

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val cb = pendingNotificationCallback
        pendingNotificationCallback = null
        cb?.invoke(granted)
    }

    private lateinit var connectivityManager: ConnectivityManager
    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            runOnUiThread { isOnline = true }
        }

        override fun onLost(network: Network) {
            runOnUiThread { isOnline = checkOnline() }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        connectivityManager = getSystemService(ConnectivityManager::class.java)
        isOnline = checkOnline()
        connectivityManager.registerDefaultNetworkCallback(networkCallback)

        deepLinkUrl = extractDeepLink(intent)

        val rawManifest = assets.open("kibanno.json").bufferedReader(Charsets.UTF_8).use { it.readText() }
        val manifest = KibannoManifest.fromJsonString(rawManifest)
        val origins = OriginPolicy.fromManifest(manifest)
        val resolver = RouteResolver.fromManifest(manifest)
        val vault = AssetVault.load(manifest.vault) { relativePath ->
            runCatching { assets.open(relativePath).use { it.readBytes() } }.getOrNull()
        }

        val bridge = AndroidBridgeController(
            activity = this,
            manifest = manifest,
            origins = origins,
            vault = vault,
            navDelegate = object : BridgeNavigationDelegate {
                override fun onNavigate(action: String, url: String) {
                    val resolvedUrl = runCatching {
                        manifest.resolvedStartUrl().resolve(url).toString()
                    }.getOrNull() ?: return
                    if (origins.isAllowedString(resolvedUrl)) {
                        runOnUiThread {
                            bridgeNavSeq += 1
                            bridgeNavEvent = BridgeNavEvent(
                                seq = bridgeNavSeq,
                                action = action,
                                url = resolvedUrl,
                            )
                        }
                    }
                }

                override fun onSetTitle(title: String) {
                    runOnUiThread { bridgeTitle = title }
                }

                override fun onDismissModal() {
                    runOnUiThread { dismissModalToken += 1 }
                }

                override fun requestNotificationPermission(onResult: (Boolean) -> Unit) {
                    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                        onResult(true)
                        return
                    }
                    val granted = ContextCompat.checkSelfPermission(
                        this@MainActivity,
                        Manifest.permission.POST_NOTIFICATIONS,
                    ) == PackageManager.PERMISSION_GRANTED
                    if (granted) {
                        onResult(true)
                    } else {
                        pendingNotificationCallback = onResult
                        notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }

                override fun currentFormFactor(): FormFactor = activeFormFactor
                override fun isOnline(): Boolean = isOnline
            },
        )

        setContent {
            KibannoShellApp(
                manifest = manifest,
                origins = origins,
                resolver = resolver,
                vault = vault,
                bridge = bridge,
                isOnline = isOnline,
                deepLinkUrl = deepLinkUrl,
                dismissModalToken = dismissModalToken,
                bridgeTitle = bridgeTitle,
                bridgeNavEvent = bridgeNavEvent,
                onFormFactorChanged = { activeFormFactor = it },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        extractDeepLink(intent)?.let { deepLinkUrl = it }
    }

    override fun onDestroy() {
        runCatching { connectivityManager.unregisterNetworkCallback(networkCallback) }
        super.onDestroy()
    }

    private fun checkOnline(): Boolean {
        val network = connectivityManager.activeNetwork ?: return false
        val caps = connectivityManager.getNetworkCapabilities(network) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
    }

    private fun extractDeepLink(intent: Intent?): String? {
        val pushUrl = intent?.getStringExtra("kibanno_url")?.takeIf { it.isNotBlank() }
        if (pushUrl != null) return pushUrl
        return if (intent?.action == Intent.ACTION_VIEW) intent.dataString else null
    }
}
