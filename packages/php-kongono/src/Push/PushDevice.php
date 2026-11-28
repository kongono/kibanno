<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

final readonly class PushDevice
{
    public function __construct(
        public PushChannel $channel,
        public string $token,
        public ?string $appId = null,
        public bool $sandbox = false,
        public ?string $endpoint = null,
        public ?string $p256dh = null,
        public ?string $auth = null,
    ) {}

    public static function apns(string $deviceToken, string $bundleId, bool $sandbox = false): self
    {
        return new self(
            channel: PushChannel::Apns,
            token: $deviceToken,
            appId: $bundleId,
            sandbox: $sandbox,
        );
    }

    public static function fcm(string $registrationToken): self
    {
        return new self(
            channel: PushChannel::Fcm,
            token: $registrationToken,
        );
    }

    public static function webPush(string $endpoint, string $p256dh = '', string $auth = ''): self
    {
        return new self(
            channel: PushChannel::WebPush,
            token: $endpoint,
            endpoint: $endpoint,
            p256dh: '' !== $p256dh ? $p256dh : null,
            auth: '' !== $auth ? $auth : null,
        );
    }
}
