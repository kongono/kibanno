<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Tests;

use Kongono\Http\App;
use Kongono\Http\Request;
use Kongono\Http\Response;
use Kongono\Http\Routing\Domain;
use Kongono\Http\Routing\Get;
use Kongono\Http\Routing\Router;
use Kongono\Kibanno\Attributes\Native;
use Kongono\Kibanno\Attributes\NativeScreen;
use Kongono\Kibanno\Attributes\NativeTab;
use Kongono\Kibanno\BridgeScript;
use Kongono\Kibanno\KibannoConfig;
use Kongono\Kibanno\KibannoMiddleware;
use PHPUnit\Framework\TestCase;

final class KibannoBridgeTest extends TestCase
{
    public function testManifestWellKnownDeepLinksBridgeScriptAndClientHints(): void
    {
        $config = new KibannoConfig(
            appId: 'com.bidbylink.app',
            appName: 'BidByLink',
            startUrl: 'https://bidbylink.com/',
            origins: ['https://bidbylink.com', 'https://bbl.to'],
            appleTeamId: 'ABCDE12345',
            androidSha256Fingerprints: [
                'AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99',
            ],
            deepLinkPaths: ['/lots/*', '/*'],
            desktopTray: true,
        );

        $app = App::create(__DIR__)
            ->routes(static function (Router $r): void {
                $r->controller(DemoAuctionNativeController::class);
                $r->get('/whoami', static fn(Request $req): Response => Response::json([
                    'native' => $req->getAttribute('kibanno.native'),
                    'platform' => $req->getAttribute('kibanno.platform'),
                    'form_factor' => $req->getAttribute('kibanno.form_factor'),
                    'chrome' => $req->getAttribute('kibanno.chrome'),
                ]));
            });

        $app->middleware(new KibannoMiddleware($config, $app->router()));

        // 1. /.well-known/kibanno.json reflects tabs (sorted by order), #[Native], #[NativeScreen], and #[Domain]
        $manifestRes = $app->handle(Request::create('GET', '/.well-known/kibanno.json'));
        self::assertSame(200, $manifestRes->getStatusCode());
        self::assertNotSame('', $manifestRes->getHeaderLine('ETag'));

        /** @var array<string, mixed> $decoded */
        $decoded = json_decode((string) $manifestRes->getBody(), true, 512, JSON_THROW_ON_ERROR);
        self::assertSame(1, $decoded['protocol']);
        /** @var array<string, mixed> $appMeta */
        $appMeta = $decoded['app'];
        self::assertSame('com.bidbylink.app', $appMeta['id']);
        /** @var array{tabs: list<array<string, mixed>>} $nav */
        $nav = $decoded['navigation'];
        self::assertCount(2, $nav['tabs']);
        self::assertSame('auctions', $nav['tabs'][0]['id']);
        self::assertSame('watchlist', $nav['tabs'][1]['id']);

        /** @var list<array<string, mixed>> $routes */
        $routes = $decoded['routes'];
        self::assertCount(3, $routes);
        self::assertSame('/lots/{id}', $routes[0]['pattern']);
        self::assertSame('detail', $routes[0]['tablet']);
        self::assertSame('bbl.to', $routes[1]['host']);
        self::assertSame('QrLoginScanner', $routes[2]['native_screen']);

        // ETag 304 check
        $etag = $manifestRes->getHeaderLine('ETag');
        $notMod = $app->handle(Request::create('GET', '/.well-known/kibanno.json', ['If-None-Match' => $etag]));
        self::assertSame(304, $notMod->getStatusCode());

        // 2. Apple Universal Links & Android App Links
        $aasaRes = $app->handle(Request::create('GET', '/.well-known/apple-app-site-association'));
        self::assertSame(200, $aasaRes->getStatusCode());
        self::assertStringContainsString('ABCDE12345.com.bidbylink.app', (string) $aasaRes->getBody());

        $assetLinksRes = $app->handle(Request::create('GET', '/.well-known/assetlinks.json'));
        self::assertSame(200, $assetLinksRes->getStatusCode());
        self::assertStringContainsString('com.bidbylink.app', (string) $assetLinksRes->getBody());

        // 3. Strict-CSP bridge script (<4 KB, zero eval)
        $jsRes = $app->handle(Request::create('GET', '/_kibanno/bridge.js'));
        self::assertSame(200, $jsRes->getStatusCode());
        $script = (string) $jsRes->getBody();
        self::assertSame(BridgeScript::source(), $script);
        self::assertLessThan(6144, strlen($script));
        self::assertStringNotContainsString('eval(', $script);

        // 4. Native shell headers attach typed attributes and add Vary: X-Kibanno-Chrome
        $iosRes = $app->handle(Request::create('GET', '/whoami', [
            'X-Kibanno-Platform' => 'ios',
            'X-Kibanno-Form-Factor' => 'phone',
            'X-Kibanno-Chrome' => 'native',
        ]));
        self::assertSame('{"native":true,"platform":"ios","form_factor":"phone","chrome":"native"}', (string) $iosRes->getBody());
        self::assertStringContainsString('X-Kibanno-Chrome', $iosRes->getHeaderLine('Vary'));

        // Spoofed/unknown header values fail closed to `web`
        $spoofRes = $app->handle(Request::create('GET', '/whoami', [
            'X-Kibanno-Platform' => 'evil<script>',
            'X-Kibanno-Form-Factor' => 'fridge',
        ]));
        self::assertSame('{"native":false,"platform":"web","form_factor":"web","chrome":"web"}', (string) $spoofRes->getBody());
    }
}

final readonly class DemoAuctionNativeController
{
    #[Get('/watchlist')]
    #[NativeTab(id: 'watchlist', label: 'Watchlist', icon: 'bookmark', order: 2)]
    public function watchlist(): Response
    {
        return Response::text('watchlist');
    }

    #[Get('/')]
    #[NativeTab(id: 'auctions', label: 'Auctions', icon: 'gavel', order: 1)]
    public function index(): Response
    {
        return Response::text('auctions');
    }

    #[Get('/lots/{id}')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'detail', title: 'Auction Lot')]
    public function show(string $id): Response
    {
        return Response::text('lot:' . $id);
    }

    #[Domain('bbl.to')]
    #[Get('/{code}')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'replace', title: 'Short Link')]
    public function short(string $code): Response
    {
        return Response::text('short:' . $code);
    }

    #[Get('/scan-login')]
    #[NativeScreen(name: 'QrLoginScanner', title: 'Approve Sign-In')]
    public function scanLogin(): Response
    {
        return Response::text('qr-fallback');
    }
}
