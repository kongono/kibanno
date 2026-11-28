<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Tests;

use InvalidArgumentException;
use Kongono\Kibanno\Push\ApnsDriver;
use Kongono\Kibanno\Push\FcmDriver;
use Kongono\Kibanno\Push\PushChannel;
use Kongono\Kibanno\Push\PushDevice;
use Kongono\Kibanno\Push\PushHttpResponse;
use Kongono\Kibanno\Push\PushMessage;
use Kongono\Kibanno\Push\PushTransportInterface;
use Kongono\Kibanno\Push\UnifiedPushDispatcher;
use Kongono\Kibanno\Push\WebPushDriver;
use PHPUnit\Framework\TestCase;

final class UnifiedPushTest extends TestCase
{
    public function testApnsFcmAndWebPushSigningDispatchUnregisterAndSsrfGuard(): void
    {
        // Generate ephemeral test keys cleanly via OpenSSL (cross-platform including Windows without OPENSSL_CONF)
        $tmpCnf = tempnam(sys_get_temp_dir(), 'kbn_ssl_');
        self::assertIsString($tmpCnf);
        file_put_contents($tmpCnf, "[req]\ndistinguished_name=dn\n[dn]\n");

        try {
            $ecKey = openssl_pkey_new([
                'private_key_type' => OPENSSL_KEYTYPE_EC,
                'curve_name' => 'prime256v1',
                'config' => $tmpCnf,
            ]);
            self::assertNotFalse($ecKey);
            $ecPem = '';
            self::assertTrue(openssl_pkey_export($ecKey, $ecPem, null, ['config' => $tmpCnf]));

            $rsaKey = openssl_pkey_new([
                'private_key_type' => OPENSSL_KEYTYPE_RSA,
                'private_key_bits' => 2048,
                'config' => $tmpCnf,
            ]);
            self::assertNotFalse($rsaKey);
            $rsaPem = '';
            self::assertTrue(openssl_pkey_export($rsaKey, $rsaPem, null, ['config' => $tmpCnf]));
        } finally {
            @unlink($tmpCnf);
        }

        $spy = new SpyPushTransport([
            // 1. APNs 200 OK
            new PushHttpResponse(200, '', ['apns-id' => 'apns-msg-01']),
            // 2. FCM OAuth2 token exchange
            new PushHttpResponse(200, '{"access_token":"ya29.test-token","expires_in":3600}'),
            // 3. FCM send 200 OK
            new PushHttpResponse(200, '{"name":"projects/bidbylink/messages/fcm-99"}'),
            // 4. WebPush 201 Created
            new PushHttpResponse(201, '', ['location' => 'https://fcm.googleapis.com/m/1']),
            // 5. APNs 410 Unregistered (triggers shouldUnregister)
            new PushHttpResponse(410, '{"reason":"Unregistered"}'),
        ]);

        $dispatcher = new UnifiedPushDispatcher(
            apns: new ApnsDriver('ABCDE12345', 'KEYID99999', $ecPem, 'com.bidbylink.app', $spy),
            fcm: new FcmDriver('bidbylink', 'push@bidbylink.iam.gserviceaccount.com', $rsaPem, $spy),
            webPush: new WebPushDriver('mailto:ops@bidbylink.com', 'BTestPublicKeyBase64Url', $ecPem, $spy),
        );

        $msg = new PushMessage(
            title: 'Outbid on kibanno.dev',
            body: 'New bid $4,300 — 2m remaining.',
            url: '/lots/42',
            badge: 3,
            collapseId: 'lot-42',
        );

        $receipts = $dispatcher->broadcast([
            PushDevice::apns(str_repeat('ab', 32), 'com.bidbylink.app', sandbox: true),
            PushDevice::fcm('fcm-registration-token-123'),
            PushDevice::webPush('https://fcm.googleapis.com/fcm/send/sub-xyz'),
        ], $msg);

        self::assertCount(3, $receipts);
        self::assertTrue($receipts[0]->ok);
        self::assertSame('apns-msg-01', $receipts[0]->providerMessageId);
        self::assertTrue($receipts[1]->ok);
        self::assertSame('projects/bidbylink/messages/fcm-99', $receipts[1]->providerMessageId);
        self::assertTrue($receipts[2]->ok);

        // Verify ES256 JWT (3 base64url segments) sent to APNs sandbox over HTTP/2
        self::assertStringStartsWith('https://api.sandbox.push.apple.com/3/device/', $spy->calls[0]['url']);
        self::assertTrue($spy->calls[0]['http2']);
        $apnsAuth = $spy->calls[0]['headers']['Authorization'] ?? '';
        self::assertStringStartsWith('bearer ', $apnsAuth);
        self::assertCount(3, explode('.', substr($apnsAuth, 7)));

        // Verify VAPID header on Web Push
        self::assertStringStartsWith('vapid t=', $spy->calls[3]['headers']['Authorization'] ?? '');

        // Dead device token (410 Unregistered) marks shouldUnregister = true
        $deadReceipt = $dispatcher->send(PushDevice::apns(str_repeat('cd', 32), 'com.bidbylink.app'), $msg);
        self::assertFalse($deadReceipt->ok);
        self::assertTrue($deadReceipt->shouldUnregister);

        // SSRF protection rejects private/loopback/http Web Push endpoints without touching transport
        $callsBefore = count($spy->calls);
        $ssrf = $dispatcher->send(PushDevice::webPush('https://127.0.0.1/internal'), $msg);
        self::assertFalse($ssrf->ok);
        self::assertTrue($ssrf->shouldUnregister);
        self::assertSame(PushChannel::WebPush, $ssrf->channel);
        self::assertCount($callsBefore, $spy->calls);

        // PushMessage rejects javascript: deep link URLs
        try {
            new PushMessage('Bad', 'Body', url: 'javascript:alert(1)');
            self::fail('Expected javascript: URL in PushMessage to throw.');
        } catch (InvalidArgumentException) {
            self::addToAssertionCount(1);
        }
    }
}

final class SpyPushTransport implements PushTransportInterface
{
    /** @var list<array{url: string, headers: array<string, string>, body: string, http2: bool}> */
    public array $calls = [];

    /** @param list<PushHttpResponse> $responses */
    public function __construct(private array $responses) {}

    public function post(
        string $url,
        array $headers,
        string $body,
        bool $http2 = false,
        int $timeoutSeconds = 10,
    ): PushHttpResponse {
        $this->calls[] = ['url' => $url, 'headers' => $headers, 'body' => $body, 'http2' => $http2];

        return array_shift($this->responses) ?? new PushHttpResponse(500, 'No stubbed response');
    }
}
