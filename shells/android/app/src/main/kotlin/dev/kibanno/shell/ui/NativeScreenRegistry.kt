package dev.kibanno.shell.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Widgets
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.kibanno.protocol.OriginPolicy

data class NativeScreenContext(
    val screenName: String,
    val routeUrl: String,
    val origins: OriginPolicy,
    val onNavigate: (String) -> Unit,
    val onClose: () -> Unit,
)

typealias NativeScreenRenderer = @Composable (NativeScreenContext) -> Unit

/**
 * Extensible pure-native Jetpack Compose escape-hatch registry.
 *
 * Register custom pure-native screens for routes decorated with `#[NativeScreen('MyScreen')]`
 * (backed by Kongono's `kongo sdk:generate --lang=kotlin` client), while shipping a built-in
 * `QrLoginScanner` screen ready for Kongono `QrLoginAuth` cross-device approval.
 */
class NativeScreenRegistry(
    initial: Map<String, NativeScreenRenderer> = defaultScreens(),
) {
    private val screens = LinkedHashMap(initial)

    fun register(name: String, renderer: NativeScreenRenderer): NativeScreenRegistry {
        screens[name] = renderer
        return this
    }

    @Composable
    fun Render(context: NativeScreenContext) {
        val renderer = screens[context.screenName]
        if (renderer != null) {
            renderer(context)
        } else {
            UnregisteredNativeScreen(context)
        }
    }

    companion object {
        fun defaultScreens(): Map<String, NativeScreenRenderer> = mapOf(
            "QrLoginScanner" to { ctx -> BuiltInQrLoginScreen(ctx) },
        )
    }
}

@Composable
private fun BuiltInQrLoginScreen(ctx: NativeScreenContext) {
    var scannedUrl by remember { mutableStateOf("") }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(Icons.Default.QrCodeScanner, contentDescription = null, tint = MaterialTheme.colorScheme.secondary)
        Spacer(Modifier.height(12.dp))
        Text("Approve Desktop Sign-In", style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            "Scan or paste a pinned Kongono QR login URL to verify the 6-digit code inside the app.",
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(16.dp))
        OutlinedTextField(
            value = scannedUrl,
            onValueChange = {
                scannedUrl = it
                errorMsg = null
            },
            label = { Text("QR Login URL") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        if (errorMsg != null) {
            Spacer(Modifier.height(6.dp))
            Text(errorMsg!!, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button(
                onClick = {
                    val trimmed = scannedUrl.trim()
                    if (ctx.origins.isAllowedString(trimmed)) {
                        ctx.onNavigate(trimmed)
                    } else {
                        errorMsg = "Blocked: QR URL is not on a pinned Kibanno origin."
                    }
                },
            ) {
                Text("Verify & Continue")
            }
            OutlinedButton(onClick = ctx.onClose) {
                Text("Cancel")
            }
        }
    }
}

@Composable
private fun UnregisteredNativeScreen(ctx: NativeScreenContext) {
    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(Icons.Default.Widgets, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.height(12.dp))
        Text("Native Screen: ${ctx.screenName}", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(6.dp))
        Text(
            "Register '${ctx.screenName}' in NativeScreenRegistry to mount your pure Jetpack Compose view.",
            style = MaterialTheme.typography.bodySmall,
        )
        Spacer(Modifier.height(16.dp))
        Button(onClick = ctx.onClose) { Text("Return to App") }
    }
}
