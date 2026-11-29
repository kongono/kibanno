<?php

declare(strict_types=1);

use BidByLink\AuctionStore;
use BidByLink\BidByLinkController;
use Kongono\Http\App;
use Kongono\Http\Response;
use Kongono\Http\Routing\Router;
use Kongono\Kibanno\KibannoConfig;
use Kongono\Kibanno\KibannoMiddleware;

require dirname(__DIR__, 3) . '/packages/php-kongono/vendor/autoload.php';
require dirname(__DIR__) . '/src/AuctionStore.php';
require dirname(__DIR__) . '/src/BidByLinkController.php';

$storePath = dirname(__DIR__) . '/var/auctions.json';
$store = new AuctionStore($storePath);

$config = new KibannoConfig(
    appId: 'com.bidbylink.app',
    appName: 'BidByLink',
    startUrl: 'http://127.0.0.1:8787/',
    origins: ['http://127.0.0.1:8787'],
    capabilities: [
        'navigation',
        'haptics',
        'biometrics',
        'keychain',
        'push',
        'share',
        'clipboard',
        'qr',
        'device',
        'network',
        'desktop.tray',
        'desktop.window',
        'desktop.notifications',
    ],
    version: '1.0.0',
    phoneChrome: 'bottom_tabs',
    tabletChrome: 'rail',
    desktopChrome: 'sidebar',
    appleTeamId: 'ABCDE12345',
    deepLinkPaths: ['/lots/*', '/*'],
    themeColor: '#6366f1',
    backgroundColor: '#0b1020',
    desktopWidth: 1200,
    desktopHeight: 820,
    desktopTray: true,
);

$app = App::create(dirname(__DIR__));
$app->container()->singleton(AuctionStore::class, static fn(): AuctionStore => $store);
$app->container()->singleton(BidByLinkController::class, static fn(): BidByLinkController => new BidByLinkController($store));

$staticFiles = [
    '/assets/zokeibi.min.css' => ['public/assets/zokeibi.min.css', 'text/css; charset=utf-8'],
    '/assets/zokeibi-runtime.js' => ['public/assets/zokeibi-runtime.js', 'text/javascript; charset=utf-8'],
    '/assets/bidbylink.css' => ['public/assets/bidbylink.css', 'text/css; charset=utf-8'],
    '/assets/bidbylink.js' => ['public/assets/bidbylink.js', 'text/javascript; charset=utf-8'],
];

$app->routes(static function (Router $r) use ($staticFiles): void {
    $r->controller(BidByLinkController::class);
    foreach ($staticFiles as $urlPath => [$relFile, $mime]) {
        $absFile = dirname(__DIR__) . '/' . $relFile;
        $r->get($urlPath, static fn(): Response => Response::text(
            (string) file_get_contents($absFile),
            200,
            [
                'Content-Type' => $mime,
                'Cache-Control' => 'public, max-age=3600',
                'X-Content-Type-Options' => 'nosniff',
            ],
        ));
    }
});

$app->middleware(new KibannoMiddleware($config, $app->router()));

$app->run();
