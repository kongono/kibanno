<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

/**
 * Single unified entry point dispatching notifications across APNs (iOS/iPadOS),
 * FCM (Android Phone & Tablet), and Web Push (Desktop/PWA).
 */
final readonly class UnifiedPushDispatcher
{
    public function __construct(
        private ?ApnsDriver $apns = null,
        private ?FcmDriver $fcm = null,
        private ?WebPushDriver $webPush = null,
    ) {}

    public function send(PushDevice $device, PushMessage $message): PushReceipt
    {
        return match ($device->channel) {
            PushChannel::Apns => null !== $this->apns
                ? $this->apns->send($device, $message)
                : new PushReceipt(false, PushChannel::Apns, 503, safeError: 'APNs driver not configured.'),
            PushChannel::Fcm => null !== $this->fcm
                ? $this->fcm->send($device, $message)
                : new PushReceipt(false, PushChannel::Fcm, 503, safeError: 'FCM driver not configured.'),
            PushChannel::WebPush => null !== $this->webPush
                ? $this->webPush->send($device, $message)
                : new PushReceipt(false, PushChannel::WebPush, 503, safeError: 'Web Push driver not configured.'),
        };
    }

    /**
     * @param list<PushDevice> $devices
     * @return list<PushReceipt>
     */
    public function broadcast(array $devices, PushMessage $message): array
    {
        $receipts = [];
        foreach ($devices as $device) {
            $receipts[] = $this->send($device, $message);
        }

        return $receipts;
    }
}
