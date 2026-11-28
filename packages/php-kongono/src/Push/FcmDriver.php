<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

/**
 * Firebase Cloud Messaging (FCM) HTTP v1 driver using OAuth2 Service Account RS256 JWTs.
 */
final class FcmDriver
{
    private ?string $cachedAccessToken = null;
    private int $tokenExpiresAt = 0;

    public function __construct(
        private readonly string $projectId,
        private readonly string $clientEmail,
        private readonly string $privateKeyPem,
        private readonly PushTransportInterface $transport = new CurlPushTransport(),
        private readonly string $tokenEndpoint = 'https://oauth2.googleapis.com/token',
    ) {}

    public function send(PushDevice $device, PushMessage $message): PushReceipt
    {
        $token = trim($device->token);
        if ('' === $token) {
            return new PushReceipt(false, PushChannel::Fcm, 400, shouldUnregister: true, safeError: 'Empty FCM token.');
        }

        $accessToken = $this->accessToken();
        if (null === $accessToken) {
            return new PushReceipt(false, PushChannel::Fcm, 401, safeError: 'Failed to obtain FCM OAuth2 access token.');
        }

        $dataMap = [];
        foreach ($message->data as $k => $v) {
            $dataMap[$k] = is_bool($v) ? ($v ? 'true' : 'false') : (string) $v;
        }
        if (null !== $message->url) {
            $dataMap['kibanno_url'] = $message->url;
        }

        $fcmMessage = [
            'token' => $token,
            'notification' => [
                'title' => $message->title,
                'body' => $message->body,
            ],
            'android' => [
                'priority' => 'HIGH',
                'ttl' => $message->ttlSeconds . 's',
            ],
        ];
        if ([] !== $dataMap) {
            $fcmMessage['data'] = $dataMap;
        }
        if (null !== $message->collapseId) {
            $fcmMessage['android']['collapse_key'] = $message->collapseId;
        }

        $url = sprintf('https://fcm.googleapis.com/v1/projects/%s/messages:send', rawurlencode($this->projectId));
        $resp = $this->transport->post(
            url: $url,
            headers: [
                'Authorization' => 'Bearer ' . $accessToken,
                'Content-Type' => 'application/json',
            ],
            body: json_encode(['message' => $fcmMessage], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES),
        );

        $decoded = json_decode($resp->body, true);
        if (200 === $resp->statusCode) {
            $msgId = is_array($decoded) && is_string($decoded['name'] ?? null) ? $decoded['name'] : null;

            return new PushReceipt(true, PushChannel::Fcm, 200, providerMessageId: $msgId);
        }

        $dead = 404 === $resp->statusCode || str_contains($resp->body, 'UNREGISTERED');

        return new PushReceipt(
            ok: false,
            channel: PushChannel::Fcm,
            statusCode: $resp->statusCode,
            shouldUnregister: $dead,
            safeError: $dead ? 'FCM registration token is unregistered.' : 'FCM delivery failed.',
        );
    }

    private function accessToken(): ?string
    {
        if (null !== $this->cachedAccessToken && time() < $this->tokenExpiresAt - 60) {
            return $this->cachedAccessToken;
        }

        $now = time();
        $assertion = PushJwtSigner::signRs256(
            ['alg' => 'RS256', 'typ' => 'JWT'],
            [
                'iss' => $this->clientEmail,
                'scope' => 'https://www.googleapis.com/auth/firebase.messaging',
                'aud' => $this->tokenEndpoint,
                'iat' => $now,
                'exp' => $now + 3600,
            ],
            $this->privateKeyPem,
        );

        $resp = $this->transport->post(
            url: $this->tokenEndpoint,
            headers: ['Content-Type' => 'application/x-www-form-urlencoded'],
            body: http_build_query([
                'grant_type' => 'urn:ietf:params:oauth:grant-type:jwt-bearer',
                'assertion' => $assertion,
            ]),
        );

        if (200 !== $resp->statusCode) {
            return null;
        }
        $decoded = json_decode($resp->body, true);
        if (!is_array($decoded) || !is_string($decoded['access_token'] ?? null)) {
            return null;
        }

        $expiresIn = is_int($decoded['expires_in'] ?? null) ? $decoded['expires_in'] : 3600;
        $this->cachedAccessToken = $decoded['access_token'];
        $this->tokenExpiresAt = $now + $expiresIn;

        return $this->cachedAccessToken;
    }
}
