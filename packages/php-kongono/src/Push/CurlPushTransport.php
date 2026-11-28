<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

use RuntimeException;

/**
 * Native PHP cURL transport with TLS verification and optional HTTP/2 (required by APNs).
 */
final readonly class CurlPushTransport implements PushTransportInterface
{
    /** @param array<string, string> $headers */
    public function post(
        string $url,
        array $headers,
        string $body,
        bool $http2 = false,
        int $timeoutSeconds = 10,
    ): PushHttpResponse {
        if (!function_exists('curl_init')) {
            throw new RuntimeException('ext-curl is required for CurlPushTransport.');
        }

        $ch = curl_init($url);
        if (false === $ch) {
            throw new RuntimeException('Failed to initialize cURL session.');
        }

        $headerLines = [];
        foreach ($headers as $k => $v) {
            $headerLines[] = $k . ': ' . $v;
        }

        /** @var array<string, string> $responseHeaders */
        $responseHeaders = [];
        curl_setopt_array($ch, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $body,
            CURLOPT_HTTPHEADER => $headerLines,
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_TIMEOUT => $timeoutSeconds,
            CURLOPT_CONNECTTIMEOUT => 5,
            CURLOPT_SSL_VERIFYPEER => true,
            CURLOPT_SSL_VERIFYHOST => 2,
            CURLOPT_FOLLOWLOCATION => false,
            CURLOPT_HEADERFUNCTION => static function ($curl, string $line) use (&$responseHeaders): int {
                $parts = explode(':', $line, 2);
                if (2 === count($parts)) {
                    $responseHeaders[strtolower(trim($parts[0]))] = trim($parts[1]);
                }

                return strlen($line);
            },
        ]);

        if ($http2 && defined('CURL_HTTP_VERSION_2_0')) {
            curl_setopt($ch, CURLOPT_HTTP_VERSION, CURL_HTTP_VERSION_2_0);
        }

        $result = curl_exec($ch);
        $status = curl_getinfo($ch, CURLINFO_RESPONSE_CODE);
        $err = curl_error($ch);

        if (!is_string($result)) {
            return new PushHttpResponse(0, '' !== $err ? $err : 'Transport error');
        }

        return new PushHttpResponse($status, $result, $responseHeaders);
    }
}
