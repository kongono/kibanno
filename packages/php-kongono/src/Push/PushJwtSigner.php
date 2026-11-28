<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

use RuntimeException;

/**
 * Pure PHP 8.5+ RFC 7515 / RFC 7518 JWS signer (ES256 P-256 and RS256) using native ext-openssl.
 */
final class PushJwtSigner
{
    /**
     * @param array<string, mixed> $header
     * @param array<string, mixed> $claims
     */
    public static function signEs256(array $header, array $claims, string $ecPrivateKeyPem): string
    {
        $signingInput = self::base64UrlEncode(json_encode($header, JSON_THROW_ON_ERROR))
            . '.'
            . self::base64UrlEncode(json_encode($claims, JSON_THROW_ON_ERROR));

        $key = openssl_pkey_get_private($ecPrivateKeyPem);
        if (false === $key) {
            throw new RuntimeException('Invalid ECDSA P-256 private key PEM.');
        }

        $derSig = '';
        if (!openssl_sign($signingInput, $derSig, $key, OPENSSL_ALGO_SHA256)) {
            throw new RuntimeException('OpenSSL ES256 signing failed.');
        }

        $rawSig = self::derToJoseEs256($derSig);

        return $signingInput . '.' . self::base64UrlEncode($rawSig);
    }

    /**
     * @param array<string, mixed> $header
     * @param array<string, mixed> $claims
     */
    public static function signRs256(array $header, array $claims, string $rsaPrivateKeyPem): string
    {
        $signingInput = self::base64UrlEncode(json_encode($header, JSON_THROW_ON_ERROR))
            . '.'
            . self::base64UrlEncode(json_encode($claims, JSON_THROW_ON_ERROR));

        $key = openssl_pkey_get_private($rsaPrivateKeyPem);
        if (false === $key) {
            throw new RuntimeException('Invalid RSA private key PEM.');
        }

        $sig = '';
        if (!openssl_sign($signingInput, $sig, $key, OPENSSL_ALGO_SHA256)) {
            throw new RuntimeException('OpenSSL RS256 signing failed.');
        }

        return $signingInput . '.' . self::base64UrlEncode($sig);
    }

    public static function base64UrlEncode(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }

    /**
     * Convert ASN.1 DER ECDSA signature into fixed 64-byte R || S IEEE P1363 format required by JWS ES256.
     */
    private static function derToJoseEs256(string $der): string
    {
        $len = strlen($der);
        if ($len < 8 || 0x30 !== ord($der[0])) {
            throw new RuntimeException('Malformed DER ECDSA signature.');
        }
        $seqByte = ord($der[1]);
        $pos = 2;
        if (($seqByte & 0x80) !== 0) {
            $pos += ($seqByte & 0x7F);
        }

        if ($pos + 2 >= $len || 0x02 !== ord($der[$pos])) {
            throw new RuntimeException('Malformed DER R integer.');
        }
        $rLen = ord($der[$pos + 1]);
        $r = substr($der, $pos + 2, $rLen);
        $pos += 2 + $rLen;

        if ($pos + 2 > $len || 0x02 !== ord($der[$pos])) {
            throw new RuntimeException('Malformed DER S integer.');
        }
        $sLen = ord($der[$pos + 1]);
        $s = substr($der, $pos + 2, $sLen);

        $r = str_pad(ltrim($r, "\x00"), 32, "\x00", STR_PAD_LEFT);
        $s = str_pad(ltrim($s, "\x00"), 32, "\x00", STR_PAD_LEFT);

        return substr($r, -32) . substr($s, -32);
    }
}
