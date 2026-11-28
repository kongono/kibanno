<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

/**
 * Apple Push Notification service (APNs) HTTP/2 driver using token-based ES256 JWT auth.
 */
final readonly class ApnsDriver
{
    public function __construct(
        private string $teamId,
        private string $keyId,
        private string $p8PrivateKeyPem,
        private string $defaultBundleId,
        private PushTransportInterface $transport = new CurlPushTransport(),
    ) {}

    public function send(PushDevice $device, PushMessage $message): PushReceipt
    {
        $token = trim($device->token);
        if ('' === $token || 1 !== preg_match('/\A[a-fA-F0-9]{32,256}\z/', $token)) {
            return new PushReceipt(false, PushChannel::Apns, 400, shouldUnregister: true, safeError: 'Invalid APNs device token format.');
        }

        $jwt = PushJwtSigner::signEs256(
            ['alg' => 'ES256', 'kid' => $this->keyId],
            ['iss' => $this->teamId, 'iat' => time()],
            $this->p8PrivateKeyPem,
        );

        $host = $device->sandbox ? 'https://api.sandbox.push.apple.com' : 'https://api.push.apple.com';
        $url = $host . '/3/device/' . $token;

        $aps = [
            'alert' => [
                'title' => $message->title,
                'body' => $message->body,
            ],
            'sound' => $message->sound,
        ];
        if (null !== $message->badge) {
            $aps['badge'] = $message->badge;
        }
        if (null !== $message->category) {
            $aps['category'] = $message->category;
        }

        $payload = ['aps' => $aps];
        if (null !== $message->url || [] !== $message->data) {
            $kbn = $message->data;
            if (null !== $message->url) {
                $kbn['url'] = $message->url;
            }
            $payload['kibanno'] = $kbn;
        }

        $headers = [
            'Authorization' => 'bearer ' . $jwt,
            'apns-topic' => $device->appId ?? $this->defaultBundleId,
            'apns-push-type' => 'alert',
            'apns-priority' => '10',
            'apns-expiration' => (string) (time() + $message->ttlSeconds),
            'Content-Type' => 'application/json',
        ];
        if (null !== $message->collapseId) {
            $headers['apns-collapse-id'] = $message->collapseId;
        }

        $resp = $this->transport->post(
            url: $url,
            headers: $headers,
            body: json_encode($payload, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES),
            http2: true,
        );

        if (200 === $resp->statusCode) {
            return new PushReceipt(
                ok: true,
                channel: PushChannel::Apns,
                statusCode: 200,
                providerMessageId: $resp->headers['apns-id'] ?? null,
            );
        }

        $reason = $this->extractReason($resp->body);
        $dead = 410 === $resp->statusCode || in_array($reason, ['BadDeviceToken', 'Unregistered', 'DeviceTokenNotForTopic'], true);

        return new PushReceipt(
            ok: false,
            channel: PushChannel::Apns,
            statusCode: $resp->statusCode,
            shouldUnregister: $dead,
            safeError: null !== $reason ? 'APNs rejected notification: ' . $reason : 'APNs delivery failed.',
        );
    }

    private function extractReason(string $body): ?string
    {
        $decoded = json_decode($body, true);
        if (is_array($decoded) && is_string($decoded['reason'] ?? null)) {
            return $decoded['reason'];
        }

        return null;
    }
}
