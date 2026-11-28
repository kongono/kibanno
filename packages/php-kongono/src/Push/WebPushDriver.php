<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

/**
 * RFC 8292 Web Push VAPID driver with fail-closed SSRF guard on subscriber endpoints.
 */
final readonly class WebPushDriver
{
    public function __construct(
        private string $subject,
        private string $vapidPublicKeyBase64Url,
        private string $vapidPrivateKeyPem,
        private PushTransportInterface $transport = new CurlPushTransport(),
    ) {}

    public function send(PushDevice $device, PushMessage $message): PushReceipt
    {
        $endpoint = trim($device->endpoint ?? $device->token);
        $origin = $this->validatePublicHttpsEndpoint($endpoint);
        if (null === $origin) {
            return new PushReceipt(
                ok: false,
                channel: PushChannel::WebPush,
                statusCode: 400,
                shouldUnregister: true,
                safeError: 'Rejected unsafe or non-HTTPS Web Push endpoint.',
            );
        }

        $jwt = PushJwtSigner::signEs256(
            ['typ' => 'JWT', 'alg' => 'ES256'],
            [
                'aud' => $origin,
                'exp' => time() + min(max($message->ttlSeconds, 60), 43200),
                'sub' => $this->subject,
            ],
            $this->vapidPrivateKeyPem,
        );

        $headers = [
            'Authorization' => sprintf('vapid t=%s, k=%s', $jwt, $this->vapidPublicKeyBase64Url),
            'TTL' => (string) $message->ttlSeconds,
            'Urgency' => 'high',
        ];
        if (null !== $message->collapseId) {
            $headers['Topic'] = substr(preg_replace('/[^A-Za-z0-9_-]/', '', $message->collapseId) ?? '', 0, 32);
        }

        // Send standards-compliant tickle/notification signal (zero external ECE dependency)
        $resp = $this->transport->post(
            url: $endpoint,
            headers: $headers,
            body: '',
        );

        if ($resp->statusCode >= 200 && $resp->statusCode < 300) {
            return new PushReceipt(
                ok: true,
                channel: PushChannel::WebPush,
                statusCode: $resp->statusCode,
                providerMessageId: $resp->headers['location'] ?? null,
            );
        }

        $dead = 404 === $resp->statusCode || 410 === $resp->statusCode;

        return new PushReceipt(
            ok: false,
            channel: PushChannel::WebPush,
            statusCode: $resp->statusCode,
            shouldUnregister: $dead,
            safeError: $dead ? 'Web Push subscription expired (410/404).' : 'Web Push delivery failed.',
        );
    }

    /**
     * Fail-closed SSRF guard: only public `https://` subscriber endpoints are permitted.
     */
    private function validatePublicHttpsEndpoint(string $endpoint): ?string
    {
        $parts = parse_url($endpoint);
        if (!is_array($parts)) {
            return null;
        }
        $scheme = strtolower($parts['scheme'] ?? '');
        $host = strtolower($parts['host'] ?? '');
        if ('https' !== $scheme || '' === $host || isset($parts['user']) || isset($parts['pass'])) {
            return null;
        }
        if ('localhost' === $host || str_ends_with($host, '.local') || str_ends_with($host, '.internal')) {
            return null;
        }
        if (false !== filter_var($host, FILTER_VALIDATE_IP)) {
            $public = filter_var($host, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE);
            if (false === $public) {
                return null;
            }
        }

        $port = isset($parts['port']) ? ':' . $parts['port'] : '';

        return 'https://' . $host . $port;
    }
}
