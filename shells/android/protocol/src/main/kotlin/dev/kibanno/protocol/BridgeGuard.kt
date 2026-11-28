package dev.kibanno.protocol

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import java.nio.charset.StandardCharsets
import java.security.MessageDigest

@Serializable
enum class BridgeErrorCode {
    @SerialName("ORIGIN_DENIED") ORIGIN_DENIED,
    @SerialName("INVALID_NONCE") INVALID_NONCE,
    @SerialName("CAPABILITY_DENIED") CAPABILITY_DENIED,
    @SerialName("UNKNOWN_ACTION") UNKNOWN_ACTION,
    @SerialName("INVALID_PAYLOAD") INVALID_PAYLOAD,
    @SerialName("UNAVAILABLE") UNAVAILABLE,
    @SerialName("USER_CANCELLED") USER_CANCELLED,
    @SerialName("INTERNAL_ERROR") INTERNAL_ERROR,
}

@Serializable
data class BridgeError(
    val code: BridgeErrorCode,
    val message: String,
)

@Serializable
data class BridgeRequest(
    val v: Int,
    val id: String,
    val nonce: String,
    val capability: Capability,
    val action: String,
    val payload: JsonObject = JsonObject(emptyMap()),
)

@Serializable
data class BridgeResponse(
    val v: Int = PROTOCOL_VERSION,
    val id: String,
    val ok: Boolean,
    val data: JsonElement? = null,
    val error: BridgeError? = null,
) {
    fun toJsonString(): String = BRIDGE_JSON.encodeToString(serializer(), this)

    companion object {
        private val BRIDGE_JSON = Json { explicitNulls = false }

        fun ok(id: String, data: JsonElement): BridgeResponse =
            BridgeResponse(v = PROTOCOL_VERSION, id = id, ok = true, data = data)

        fun err(id: String, code: BridgeErrorCode, message: String): BridgeResponse =
            BridgeResponse(v = PROTOCOL_VERSION, id = id, ok = false, error = BridgeError(code, message))
    }
}

/**
 * Zero-trust gate executed on every WebView -> Android bridge call before OS handlers run.
 */
class BridgeGuard private constructor(
    private val origins: OriginPolicy,
    private val capabilities: Set<Capability>,
    private val sessionNonceBytes: ByteArray,
) {
    fun authorize(callerUrl: String?, request: BridgeRequest): BridgeResponse? {
        if (callerUrl.isNullOrBlank() || !origins.isAllowedString(callerUrl)) {
            return BridgeResponse.err(
                request.id,
                BridgeErrorCode.ORIGIN_DENIED,
                "bridge call denied: caller origin is not pinned",
            )
        }
        if (request.v != PROTOCOL_VERSION) {
            return BridgeResponse.err(
                request.id,
                BridgeErrorCode.INVALID_PAYLOAD,
                "unsupported bridge protocol version",
            )
        }
        val reqNonceBytes = request.nonce.toByteArray(StandardCharsets.UTF_8)
        if (request.nonce.length < 16 || !MessageDigest.isEqual(reqNonceBytes, sessionNonceBytes)) {
            return BridgeResponse.err(
                request.id,
                BridgeErrorCode.INVALID_NONCE,
                "invalid bridge session nonce",
            )
        }
        if (!capabilities.contains(request.capability)) {
            return BridgeResponse.err(
                request.id,
                BridgeErrorCode.CAPABILITY_DENIED,
                "capability '${request.capability.wireName}' is not enabled in kibanno.json",
            )
        }
        if (!request.capability.allowedActions.contains(request.action)) {
            return BridgeResponse.err(
                request.id,
                BridgeErrorCode.UNKNOWN_ACTION,
                "action '${request.action}' is not allowed for capability '${request.capability.wireName}'",
            )
        }
        return null
    }

    companion object {
        fun fromManifest(manifest: KibannoManifest, sessionNonce: String): BridgeGuard {
            val origins = OriginPolicy.fromManifest(manifest)
            return BridgeGuard(
                origins = origins,
                capabilities = manifest.capabilities.toSet(),
                sessionNonceBytes = sessionNonce.toByteArray(StandardCharsets.UTF_8),
            )
        }
    }
}
