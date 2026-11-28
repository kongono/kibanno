<?php

declare(strict_types=1);

use Kongono\Http\App;
use Kongono\Http\Request;
use Kongono\Http\Response;
use Kongono\Http\Routing\Domain;
use Kongono\Http\Routing\Get;
use Kongono\Http\Routing\Router;
use Kongono\Kibanno\Attributes\Native;
use Kongono\Kibanno\Attributes\NativeScreen;
use Kongono\Kibanno\Attributes\NativeTab;
use Kongono\Kibanno\KibannoConfig;
use Kongono\Kibanno\KibannoMiddleware;

require dirname(__DIR__, 3) . '/packages/php-kongono/vendor/autoload.php';

final readonly class StarterAppController
{
    #[Get('/', name: 'auctions.index')]
    #[NativeTab(id: 'auctions', label: 'Auctions', icon: 'gavel', order: 1)]
    public function index(Request $req): Response
    {
        return self::renderPage(
            req: $req,
            title: 'Live Auctions — Kibanno Starter',
            heading: 'Live Domain Auctions',
            body: <<<'HTML'
            <div class="grid">
              <article class="card">
                <span class="badge">Ends in 04:12</span>
                <h2>kibanno.dev</h2>
                <p class="muted">Current bid <strong>$4,250</strong> · 18 bids</p>
                <div class="row">
                  <a class="btn primary" href="/lots/42" data-kbn-haptic="light">Inspect Lot</a>
                  <button class="btn" type="button" data-kbn-share="https://bbl.to/kbn42" data-kbn-share-title="kibanno.dev on BidByLink">Share</button>
                </div>
              </article>
              <article class="card">
                <span class="badge">Popcorn Bid</span>
                <h2>kongono.io</h2>
                <p class="muted">Current bid <strong>$9,800</strong> · 41 bids</p>
                <div class="row">
                  <a class="btn primary" href="/lots/88" data-kbn-haptic="light">Inspect Lot</a>
                  <button class="btn" type="button" data-kbn-notify="You are winning kongono.io at $9,800!" data-kbn-notify-title="Kibanno Alert">Test OS Notify</button>
                </div>
              </article>
            </div>
            <section class="card" style="margin-top:1rem">
              <h3>Zero-Trust Native Bridge Diagnostics</h3>
              <p class="muted">Origin pinned · 256-bit session nonce · Strict CSP · Zero inline JS</p>
              <div class="row">
                <button class="btn" id="btn-device-info" type="button">Inspect Native Device Info</button>
                <button class="btn" id="btn-keychain" type="button">Test OS Keychain</button>
                <a class="btn" href="https://example.com" data-kbn-nav="open_external">External Link (Escapes Shell)</a>
              </div>
              <pre id="bridge-out" class="code">Waiting for bridge call…</pre>
            </section>
            HTML,
        );
    }

    #[Get('/watchlist', name: 'auctions.watchlist')]
    #[NativeTab(id: 'watchlist', label: 'Watchlist', icon: 'bookmark', order: 2)]
    public function watchlist(Request $req): Response
    {
        return self::renderPage(
            req: $req,
            title: 'Watchlist — Kibanno Starter',
            heading: 'Your Watchlist',
            body: '<div class="card"><p class="muted">2 domains tracked with sub-second SSE patches and native OS notifications.</p><a class="btn primary" href="/">Back to Auctions</a></div>',
        );
    }

    #[Get('/account', name: 'account.index')]
    #[NativeTab(id: 'account', label: 'Account', icon: 'user', order: 3)]
    public function account(Request $req): Response
    {
        return self::renderPage(
            req: $req,
            title: 'Account — Kibanno Starter',
            heading: 'Account & Security',
            body: '<div class="card"><p class="muted">Hardware-backed OS Keychain/Keystore + cross-device QR sign-in ready.</p><a class="btn primary" href="/scan-login">Scan Desktop QR</a></div>',
        );
    }

    #[Get('/lots/{id:[0-9]+}', name: 'lots.show')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'detail', title: 'Auction Lot')]
    public function showLot(string $id, Request $req): Response
    {
        $safeId = htmlspecialchars($id, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');

        return self::renderPage(
            req: $req,
            title: 'Lot #' . $safeId . ' — Kibanno Starter',
            heading: 'Auction Lot #' . $safeId,
            body: sprintf(
                '<div class="card"><p class="muted">Presented natively as <code>push</code> on Phone and <code>detail</code> on Tablet/Desktop.</p><div class="row"><button class="btn primary" type="button" data-kbn-haptic="medium" data-kbn-notify="Bid confirmed on Lot #%s!" data-kbn-notify-title="Bid Placed">Place Bid (+$50)</button><a class="btn" href="/">Back</a></div></div>',
                $safeId,
            ),
        );
    }

    #[Domain('bbl.to')]
    #[Get('/{code:[A-Za-z0-9_-]{3,32}}', name: 'short.resolve')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'replace', title: 'Short Link')]
    public function shortLink(string $code): Response
    {
        return Response::json(['short' => true, 'code' => $code]);
    }

    #[Get('/scan-login', name: 'auth.qr')]
    #[NativeScreen(name: 'QrLoginScanner', title: 'Approve Sign-In')]
    public function scanLogin(Request $req): Response
    {
        return self::renderPage(
            req: $req,
            title: 'QR Sign-In — Kibanno Starter',
            heading: 'Cross-Device QR Login',
            body: '<div class="card"><p class="muted">On iOS/Android this route binds to the pure-native <code>QrLoginScanner</code> screen; on Desktop/Web it falls back cleanly.</p><a class="btn" href="/">Done</a></div>',
        );
    }

    private static function renderPage(Request $req, string $title, string $heading, string $body): Response
    {
        $platform = is_string($req->getAttribute('kibanno.platform')) ? $req->getAttribute('kibanno.platform') : 'web';
        $chrome = is_string($req->getAttribute('kibanno.chrome')) ? $req->getAttribute('kibanno.chrome') : 'web';
        $safeTitle = htmlspecialchars($title, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
        $safeHeading = htmlspecialchars($heading, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');

        $html = <<<HTML
<!doctype html>
<html lang="en" data-kibanno-platform="{$platform}" data-kibanno-chrome="{$chrome}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <title>{$safeTitle}</title>
  <link rel="stylesheet" href="/assets/starter.css">
</head>
<body>
  <header class="web-nav z-web-only">
    <strong>Kibanno Starter</strong>
    <nav>
      <a href="/">Auctions</a>
      <a href="/watchlist">Watchlist</a>
      <a href="/account">Account</a>
    </nav>
  </header>
  <main class="shell">
    <h1>{$safeHeading}</h1>
    {$body}
  </main>
  <script src="/_kibanno/bridge.js" defer></script>
  <script src="/assets/starter.js" defer></script>
</body>
</html>
HTML;

        return Response::html($html, 200, [
            'Content-Security-Policy' => "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'self'",
            'X-Content-Type-Options' => 'nosniff',
        ]);
    }
}

$config = new KibannoConfig(
    appId: 'dev.kibanno.starter',
    appName: 'Kibanno Starter',
    startUrl: 'http://127.0.0.1:8787/',
    origins: ['http://127.0.0.1:8787'],
    desktopTray: true,
);

$app = App::create(__DIR__)
    ->routes(static function (Router $r): void {
        $r->controller(StarterAppController::class);
        $r->get('/assets/starter.css', static fn(): Response => Response::text(
            (string) file_get_contents(__DIR__ . '/assets/starter.css'),
            200,
            ['Content-Type' => 'text/css; charset=utf-8', 'X-Content-Type-Options' => 'nosniff'],
        ));
        $r->get('/assets/starter.js', static fn(): Response => Response::text(
            (string) file_get_contents(__DIR__ . '/assets/starter.js'),
            200,
            ['Content-Type' => 'text/javascript; charset=utf-8', 'X-Content-Type-Options' => 'nosniff'],
        ));
    });

$app->middleware(new KibannoMiddleware($config, $app->router()));

$app->run();
