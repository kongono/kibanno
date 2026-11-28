package dev.kibanno.protocol

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File
import java.net.URI

class ProtocolContractTest {
    private fun loadVector(name: String): String {
        val candidates = listOf(
            File("../../../spec/vectors/$name"),
            File("../../spec/vectors/$name"),
            File("spec/vectors/$name"),
        )
        val file = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate golden vector $name from ${File(".").absolutePath}")
        return file.readText(Charsets.UTF_8)
    }

    @Test
    fun goldenBidByLinkVectorMatchesRustParityAcrossPhoneTabletAndDesktop() {
        val manifest = KibannoManifest.fromJsonString(loadVector("valid-bidbylink.json"))
        assertEquals("com.bidbylink.app", manifest.app.id)
        assertEquals(4, manifest.navigation.tabs.size)

        val resolver = RouteResolver.fromManifest(manifest)

        val lotUrl = URI("https://bidbylink.com/lots/42")
        assertEquals(Presentation.PUSH, resolver.resolve(lotUrl, FormFactor.PHONE).presentation)
        assertEquals(Presentation.DETAIL, resolver.resolve(lotUrl, FormFactor.TABLET).presentation)
        assertEquals(Presentation.DETAIL, resolver.resolve(lotUrl, FormFactor.DESKTOP).presentation)

        val bidUrl = URI("https://bidbylink.com/lots/42/bid")
        assertEquals(Presentation.SHEET, resolver.resolve(bidUrl, FormFactor.PHONE).presentation)
        assertEquals(Presentation.MODAL, resolver.resolve(bidUrl, FormFactor.TABLET).presentation)

        val shortUrl = URI("https://bbl.to/x8K2")
        val shortRes = resolver.resolve(shortUrl, FormFactor.PHONE)
        assertEquals(Presentation.PUSH, shortRes.presentation)
        assertEquals("Short Link", shortRes.title)

        val scanUrl = URI("https://bidbylink.com/scan-login")
        val scanPhone = resolver.resolve(scanUrl, FormFactor.PHONE)
        assertEquals(Presentation.NATIVE, scanPhone.presentation)
        assertEquals("QrLoginScanner", scanPhone.nativeScreen)

        val evilUrl = URI("https://evil.example/lots/42")
        assertEquals(Presentation.EXTERNAL, resolver.resolve(evilUrl, FormFactor.PHONE).presentation)
        assertEquals(Presentation.EXTERNAL, resolver.resolve(evilUrl, FormFactor.TABLET).presentation)
    }

    @Test
    fun invalidOriginBypassVectorFailsClosed() {
        try {
            KibannoManifest.fromJsonString(loadVector("invalid-origin-bypass.json"))
            fail("Expected invalid-origin-bypass.json to fail validation")
        } catch (_: ProtocolException) {
            // expected
        }
    }

    @Test
    fun originPolicyBlocksSmugglingWildcardsAndNonHttpSchemes() {
        try {
            OriginPolicy.parse(listOf("https://*.bidbylink.com"))
            fail("Expected wildcard origin to fail")
        } catch (_: ProtocolException) {
            // expected
        }

        val policy = OriginPolicy.parse(listOf("https://bidbylink.com", "http://127.0.0.1:8787"))
        assertTrue(policy.isAllowedString("https://bidbylink.com/lots/1"))
        assertTrue(policy.isAllowedString("https://BIDBYLINK.COM.:443/lots/1"))
        assertTrue(policy.isAllowedString("http://127.0.0.1:8787/"))

        assertFalse(policy.isAllowedString("http://bidbylink.com/lots/1"))
        assertFalse(policy.isAllowedString("https://bidbylink.com.evil.com/"))
        assertFalse(policy.isAllowedString("https://user:pass@bidbylink.com/"))
        assertFalse(policy.isAllowedString("javascript:alert(1)"))
        assertFalse(policy.isAllowedString("file:///etc/passwd"))
        assertFalse(policy.isAllowedString("http://127.0.0.1:9999/"))
    }

    @Test
    fun zeroTrustBridgeGuardEnforcesOriginNonceCapabilityAndAction() {
        val manifest = KibannoManifest.fromJsonString(loadVector("valid-bidbylink.json"))
        val nonce = "kbn_nonce_0123456789abcdef0123456789abcdef"
        val guard = BridgeGuard.fromManifest(manifest, nonce)

        val valid = BridgeRequest(
            v = 1,
            id = "req-1",
            nonce = nonce,
            capability = Capability.HAPTICS,
            action = "impact",
            payload = buildJsonObject { put("style", "medium") },
        )
        assertNull(guard.authorize("https://bidbylink.com/lots/42", valid))

        val deniedOrigin = guard.authorize("https://phishing.example/lots/42", valid)
        assertEquals(BridgeErrorCode.ORIGIN_DENIED, deniedOrigin?.error?.code)

        val badNonce = guard.authorize(
            "https://bidbylink.com/lots/42",
            valid.copy(nonce = "kbn_wrong_0000000000000000000000000000000"),
        )
        assertEquals(BridgeErrorCode.INVALID_NONCE, badNonce?.error?.code)

        val deniedCap = guard.authorize(
            "https://bidbylink.com/lots/42",
            valid.copy(capability = Capability.PUSH, action = "get_token"),
        )
        assertEquals(BridgeErrorCode.CAPABILITY_DENIED, deniedCap?.error?.code)

        val badAction = guard.authorize(
            "https://bidbylink.com/lots/42",
            valid.copy(action = "exec_shell"),
        )
        assertEquals(BridgeErrorCode.UNKNOWN_ACTION, badAction?.error?.code)
    }

    @Test
    fun assetVaultVerifiesSha384AndRejectsTampering() {
        val css = ":root { --z-accent: oklch(0.62 0.22 260); }".toByteArray(Charsets.UTF_8)
        val sri = AssetVault.computeSha384Sri(css)
        assertTrue(AssetVault.verifySha384Sri(css, sri))

        val cfg = VaultConfig(
            enabled = true,
            assets = listOf(
                VaultAsset(
                    urlPath = "/assets/zokeibi.css",
                    localFile = "zokeibi.css",
                    sha384 = sri,
                    contentType = "text/css; charset=utf-8",
                ),
            ),
        )
        val vault = AssetVault.load(cfg) { if (it == "zokeibi.css") css else null }
        assertEquals(1, vault.size)
        assertNotNull(vault.get("/assets/zokeibi.css?v=99"))

        try {
            AssetVault.load(cfg) { "/* tampered */".toByteArray(Charsets.UTF_8) }
            fail("Expected tampered vault asset to fail SHA-384 check")
        } catch (_: ProtocolException) {
            // expected
        }
    }
}
