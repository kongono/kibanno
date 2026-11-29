import Foundation

public enum BridgeErrorCode: String, Codable, Sendable, Equatable {
    case originDenied = "ORIGIN_DENIED"
    case invalidNonce = "INVALID_NONCE"
    case capabilityDenied = "CAPABILITY_DENIED"
    case unknownAction = "UNKNOWN_ACTION"
    case invalidPayload = "INVALID_PAYLOAD"
    case unavailable = "UNAVAILABLE"
    case userCancelled = "USER_CANCELLED"
    case internalError = "INTERNAL_ERROR"
}

public struct BridgeError: Codable, Sendable, Equatable {
    public let code: BridgeErrorCode
    public let message: String

    public init(code: BridgeErrorCode, message: String) {
        self.code = code
        self.message = message
    }
}

public enum JSONValue: Codable, Sendable, Equatable {
    case string(String)
    case number(Double)
    case bool(Bool)
    case object([String: JSONValue])
    case array([JSONValue])
    case null

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() {
            self = .null
        } else if let b = try? c.decode(Bool.self) {
            self = .bool(b)
        } else if let n = try? c.decode(Double.self) {
            self = .number(n)
        } else if let s = try? c.decode(String.self) {
            self = .string(s)
        } else if let a = try? c.decode([JSONValue].self) {
            self = .array(a)
        } else if let o = try? c.decode([String: JSONValue].self) {
            self = .object(o)
        } else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "Unsupported JSON value")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .string(let s): try c.encode(s)
        case .number(let n): try c.encode(n)
        case .bool(let b): try c.encode(b)
        case .object(let o): try c.encode(o)
        case .array(let a): try c.encode(a)
        case .null: try c.encodeNil()
        }
    }

    public var stringValue: String? {
        if case .string(let s) = self { return s }
        return nil
    }

    public var numberValue: Double? {
        if case .number(let n) = self { return n }
        return nil
    }
}

public struct BridgeRequest: Codable, Sendable, Equatable {
    public let v: Int
    public let id: String
    public let nonce: String
    public let capability: Capability
    public let action: String
    public let payload: [String: JSONValue]

    public init(
        v: Int = kibannoProtocolVersion,
        id: String,
        nonce: String,
        capability: Capability,
        action: String,
        payload: [String: JSONValue] = [:]
    ) {
        self.v = v
        self.id = id
        self.nonce = nonce
        self.capability = capability
        self.action = action
        self.payload = payload
    }
}

public struct BridgeResponse: Codable, Sendable, Equatable {
    public let v: Int
    public let id: String
    public let ok: Bool
    public let data: JSONValue?
    public let error: BridgeError?

    public static func ok(id: String, data: JSONValue) -> BridgeResponse {
        BridgeResponse(v: kibannoProtocolVersion, id: id, ok: true, data: data, error: nil)
    }

    public static func err(id: String, code: BridgeErrorCode, message: String) -> BridgeResponse {
        BridgeResponse(v: kibannoProtocolVersion, id: id, ok: false, data: nil, error: BridgeError(code: code, message: message))
    }

    public func toJSONString() -> String {
        guard let data = try? JSONEncoder().encode(self), let s = String(data: data, encoding: .utf8) else {
            return #"{"v":1,"id":"","ok":false,"error":{"code":"INTERNAL_ERROR","message":"encoding error"}}"#
        }
        return s
    }
}

/// Zero-trust runtime gate executed before any Apple OS capability handler runs.
public struct BridgeGuard: Sendable {
    private let origins: OriginPolicy
    private let capabilities: Set<Capability>
    private let sessionNonceBytes: [UInt8]

    public static func fromManifest(_ manifest: KibannoManifest, sessionNonce: String) throws -> BridgeGuard {
        let origins = try OriginPolicy.fromManifest(manifest)
        return BridgeGuard(
            origins: origins,
            capabilities: Set(manifest.capabilities),
            sessionNonceBytes: Array(sessionNonce.utf8)
        )
    }

    public func authorize(callerURL: String?, request: BridgeRequest) -> BridgeResponse? {
        guard let caller = callerURL, !caller.isEmpty, origins.isAllowedString(caller) else {
            return .err(id: request.id, code: .originDenied, message: "bridge call denied: caller origin is not pinned")
        }
        guard request.v == kibannoProtocolVersion else {
            return .err(id: request.id, code: .invalidPayload, message: "unsupported bridge protocol version")
        }
        guard request.nonce.count >= 16, constantTimeEqual(Array(request.nonce.utf8), sessionNonceBytes) else {
            return .err(id: request.id, code: .invalidNonce, message: "invalid bridge session nonce")
        }
        guard capabilities.contains(request.capability) else {
            return .err(
                id: request.id,
                code: .capabilityDenied,
                message: "capability '\(request.capability.rawValue)' is not enabled in kibanno.json"
            )
        }
        guard request.capability.allowedActions.contains(request.action) else {
            return .err(
                id: request.id,
                code: .unknownAction,
                message: "action '\(request.action)' is not allowed for capability '\(request.capability.rawValue)'"
            )
        }
        return nil
    }
}

internal func constantTimeEqual(_ a: [UInt8], _ b: [UInt8]) -> Bool {
    guard a.count == b.count else { return false }
    var diff: UInt8 = 0
    for i in 0..<a.count {
        diff |= a[i] ^ b[i]
    }
    return diff == 0
}
