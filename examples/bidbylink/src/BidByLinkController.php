<?php

declare(strict_types=1);

namespace BidByLink;

use Kongono\Http\Request;
use Kongono\Http\Response;
use Kongono\Http\Routing\Domain;
use Kongono\Http\Routing\Get;
use Kongono\Http\Routing\Post;
use Kongono\Kibanno\Attributes\Native;
use Kongono\Kibanno\Attributes\NativeScreen;
use Kongono\Kibanno\Attributes\NativeTab;

final readonly class BidByLinkController
{
    public function __construct(
        private AuctionStore $store,
    ) {}

    #[Get('/', name: 'auctions.index')]
    #[NativeTab(id: 'auctions', label: 'Auctions', icon: 'gavel', order: 1)]
    public function index(Request $req): Response
    {
        $state = $this->store->state();
        $query = trim((string) ($req->query('q') ?? ''));
        $cat = trim((string) ($req->query('cat') ?? 'All'));
        $watched = $state['watchlist'];

        $filtered = array_values(array_filter($state['lots'], static function (array $lot) use ($query, $cat): bool {
            if ('' !== $cat && 'All' !== $cat && strcasecmp((string) ($lot['category'] ?? ''), $cat) !== 0) {
                return false;
            }
            if ('' !== $query) {
                $hay = strtolower((string) ($lot['domain'] ?? '') . ' ' . (string) ($lot['tagline'] ?? '') . ' ' . (string) ($lot['category'] ?? ''));

                return str_contains($hay, strtolower($query));
            }

            return true;
        }));

        $totalVol = 0;
        $totalBids = 0;
        foreach ($state['lots'] as $l) {
            $totalVol += (int) ($l['current_bid'] ?? 0);
            $totalBids += (int) ($l['bid_count'] ?? 0);
        }

        $cats = ['All', 'Framework', 'DevTools', 'AI', 'Short 3L'];
        $catPills = '';
        foreach ($cats as $c) {
            $active = strcasecmp($cat, $c) === 0 ? ' is-active' : '';
            $href = 'All' === $c ? '/' : '/?cat=' . rawurlencode($c);
            $catPills .= sprintf('<a class="bbl-pill%s" href="%s" data-kbn-haptic="selection">%s</a>', $active, $href, self::e($c));
        }

        $cardsHtml = '';
        foreach ($filtered as $lot) {
            $id = (int) $lot['id'];
            $isWatched = in_array($id, $watched, true);
            $cardsHtml .= $this->renderLotCard($lot, $isWatched);
        }
        if ('' === $cardsHtml) {
            $cardsHtml = '<div class="z-card"><p class="z-muted">No auctions match that filter.</p><a class="z-btn z-btn-primary" href="/">Clear filters</a></div>';
        }

        $safeQ = self::e($query);
        $volFmt = '$' . number_format($totalVol);
        $watchCount = count($watched);
        $deviceBadge = self::e($this->deviceLabel($req));

        $body = <<<HTML
        <section class="bbl-hero">
          <div class="bbl-hero-top">
            <div>
              <span class="z-badge z-badge-emerald"><span class="z-badge-dot"></span><span id="bbl-device-badge">Live Sync · {$deviceBadge}</span></span>
              <h1 class="bbl-h1">Live Domain Auctions</h1>
            </div>
            <a class="z-btn z-btn-outline z-btn-sm" href="/scan-login" data-kbn-haptic="light">QR Sign-In</a>
          </div>
          <div class="bbl-kpis">
            <div class="bbl-kpi"><span class="bbl-kpi-label">Active Volume</span><strong class="z-tabular" id="kpi-volume">{$volFmt}</strong></div>
            <div class="bbl-kpi"><span class="bbl-kpi-label">Total Bids</span><strong class="z-tabular" id="kpi-bids">{$totalBids}</strong></div>
            <div class="bbl-kpi"><span class="bbl-kpi-label">Watching</span><strong class="z-tabular" id="kpi-watch">{$watchCount}</strong></div>
          </div>
          <form class="bbl-search" method="GET" action="/">
            <input class="z-input" type="search" name="q" value="{$safeQ}" placeholder="Search domains (e.g. kibanno, ai, bbl)…" autocomplete="off">
            <button class="z-btn z-btn-primary" type="submit" data-kbn-haptic="light">Search</button>
          </form>
          <div class="bbl-pills">{$catPills}</div>
        </section>
        <section class="bbl-grid" data-bbl-live-grid="true">
          {$cardsHtml}
        </section>
        HTML;

        return $this->page($req, 'BidByLink — Live Auctions', $body, 'auctions');
    }

    #[Get('/watchlist', name: 'auctions.watchlist')]
    #[NativeTab(id: 'watchlist', label: 'Watchlist', icon: 'bookmark', order: 2)]
    public function watchlist(Request $req): Response
    {
        $state = $this->store->state();
        $watchedIds = $state['watchlist'];
        $cards = '';
        foreach ($state['lots'] as $lot) {
            if (in_array((int) $lot['id'], $watchedIds, true)) {
                $cards .= $this->renderLotCard($lot, true);
            }
        }
        if ('' === $cards) {
            $cards = '<div class="z-card"><h3 style="margin-top:0">Your watchlist is empty</h3><p class="z-muted">Star any auction lot to track live countdowns and outbid alerts.</p><a class="z-btn z-btn-primary" href="/">Browse Live Auctions</a></div>';
        }

        $count = count($watchedIds);
        $body = <<<HTML
        <section class="bbl-hero">
          <span class="z-badge z-badge-primary">Synced Across Devices</span>
          <h1 class="bbl-h1">Watchlist ({$count})</h1>
          <p class="z-muted">Lots starred on your Phone or Desktop stay synced automatically.</p>
        </section>
        <section class="bbl-grid" data-bbl-live-grid="true">
          {$cards}
        </section>
        HTML;

        return $this->page($req, 'Watchlist — BidByLink', $body, 'watchlist');
    }

    #[Get('/activity', name: 'auctions.activity')]
    #[NativeTab(id: 'activity', label: 'Activity', icon: 'bell', order: 3)]
    public function activity(Request $req): Response
    {
        $state = $this->store->state();
        $rows = '';
        foreach ($state['activity'] as $item) {
            $lotId = (int) ($item['lot_id'] ?? 0);
            $domain = self::e((string) ($item['domain'] ?? ''));
            $amount = '$' . number_format((int) ($item['amount'] ?? 0));
            $bidder = self::e((string) ($item['bidder'] ?? ''));
            $device = self::e((string) ($item['device'] ?? 'Web'));
            $popcorn = !empty($item['popcorn']) ? '<span class="z-badge z-badge-amber">Popcorn +5m</span>' : '';
            $at = self::e((string) ($item['at'] ?? ''));
            $rows .= <<<HTML
            <a class="bbl-activity-row" href="/lots/{$lotId}" data-kbn-haptic="selection">
              <div class="bbl-activity-main">
                <div class="z-row">
                  <strong>{$domain}</strong>
                  <span class="z-badge">{$device}</span>
                  {$popcorn}
                </div>
                <span class="z-muted">{$bidder} placed a bid · <span class="z-mono">{$at}</span></span>
              </div>
              <strong class="bbl-price z-tabular">{$amount}</strong>
            </a>
            HTML;
        }

        $body = <<<HTML
        <section class="bbl-hero">
          <div class="bbl-hero-top">
            <div>
              <span class="z-badge z-badge-emerald"><span class="z-badge-dot"></span>Cross-Device Feed</span>
              <h1 class="bbl-h1">Live Bid Activity</h1>
            </div>
            <button class="z-btn z-btn-outline z-btn-sm" type="button" data-kbn-notify="You are winning kibanno.dev — 2m left!" data-kbn-notify-title="BidByLink Alert" data-kbn-haptic="light">Test Alert</button>
          </div>
          <p class="z-muted">Place a bid on Desktop and watch it appear here on Mobile (and vice versa) tagged with its real OS & form factor.</p>
        </section>
        <section class="z-stack-sm" id="bbl-activity-list">
          {$rows}
        </section>
        HTML;

        return $this->page($req, 'Activity — BidByLink', $body, 'activity');
    }

    #[Get('/account', name: 'account.index')]
    #[NativeTab(id: 'account', label: 'Account', icon: 'user', order: 4)]
    public function account(Request $req): Response
    {
        $platform = self::e((string) ($req->getAttribute('kibanno.platform') ?? 'web'));
        $ff = self::e((string) ($req->getAttribute('kibanno.form_factor') ?? 'web'));
        $chrome = self::e((string) ($req->getAttribute('kibanno.chrome') ?? 'web'));

        $body = <<<HTML
        <section class="bbl-hero">
          <span class="z-badge z-badge-primary">Zero-Trust Shell</span>
          <h1 class="bbl-h1">Device &amp; Security Lab</h1>
          <p class="z-muted" id="bbl-env-badge">Runtime hints: <code class="z-mono">{$platform}</code> · <code class="z-mono">{$ff}</code> · chrome=<code class="z-mono">{$chrome}</code></p>
        </section>

        <section class="z-stack">
          <article class="z-card z-stack-sm">
            <h2 class="bbl-h2">Interactive Native Capabilities</h2>
            <p class="z-muted">Every button below calls the Kibanno zero-trust bridge (256-bit session nonce + pinned origin + strict CSP, zero inline scripts).</p>
            <div class="bbl-actions-grid">
              <button class="z-btn z-btn-primary" type="button" data-bbl-bridge="device">Device Info</button>
              <button class="z-btn" type="button" data-bbl-bridge="biometrics">Biometrics (Face/Touch)</button>
              <button class="z-btn" type="button" data-bbl-bridge="keychain">Keychain Round-Trip</button>
              <button class="z-btn" type="button" data-kbn-haptic="heavy" data-bbl-bridge="haptic">Heavy Haptic</button>
              <button class="z-btn" type="button" data-kbn-share="https://bbl.to/kbn42" data-kbn-share-title="kibanno.dev on BidByLink">Native Share Sheet</button>
              <button class="z-btn" type="button" data-bbl-bridge="clipboard">Clipboard Copy &amp; Read</button>
              <button class="z-btn" type="button" data-bbl-bridge="push">Push Permission &amp; Token</button>
              <button class="z-btn" type="button" data-kbn-notify="Outbid alert on kibanno.dev!" data-kbn-notify-title="BidByLink Desktop">OS Notification</button>
              <a class="z-btn" href="/scan-login">Live Camera QR Scanner</a>
              <a class="z-btn" href="https://zokeibi.com" data-kbn-nav="open_external">External Escape Test ↗</a>
            </div>
            <pre class="z-code" id="bbl-bridge-out">Tap any native capability to inspect the live response…</pre>
          </article>

          <article class="z-card z-between">
            <div>
              <strong>Reset Demo Auctions</strong>
              <p class="z-muted" style="margin:0.2rem 0 0">Restore all 6 sample domain auctions and fresh countdown timers.</p>
            </div>
            <form method="POST" action="/api/reset">
              <button class="z-btn z-btn-danger z-btn-sm" type="submit" data-kbn-haptic="medium">Reset Data</button>
            </form>
          </article>
        </section>
        HTML;

        return $this->page($req, 'Account — BidByLink', $body, 'account');
    }

    #[Get('/lots/{id:[0-9]+}', name: 'lots.show')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'detail', title: 'Auction Lot')]
    public function showLot(string $id, Request $req): Response
    {
        $lotId = (int) $id;
        $state = $this->store->state();
        $lot = $this->store->findLot($lotId);
        if (null === $lot) {
            return $this->page($req, 'Lot Not Found — BidByLink', '<div class="z-card"><h2>Auction lot not found</h2><a class="z-btn z-btn-primary" href="/">Back to Auctions</a></div>', 'auctions');
        }

        $domain = self::e((string) $lot['domain']);
        $shortCode = self::e((string) $lot['short_code']);
        $tagline = self::e((string) $lot['tagline']);
        $cat = self::e((string) $lot['category']);
        $currentBid = (int) $lot['current_bid'];
        $bidCount = (int) $lot['bid_count'];
        $estVal = '$' . number_format((int) $lot['est_value']);
        $leader = self::e((string) $lot['leader']);
        $endsIso = self::e((string) $lot['ends_iso']);
        $nowIso = gmdate('Y-m-d\TH:i:s\Z');
        $isWatched = in_array($lotId, $state['watchlist'], true);
        $watchLabel = $isWatched ? '★ Watching' : '☆ Watch';
        $reserveBadge = !empty($lot['reserve_met'])
            ? '<span class="z-badge z-badge-emerald">Reserve Met</span>'
            : '<span class="z-badge z-badge-amber">No Reserve</span>';

        $b1 = $currentBid + 50;
        $b2 = $currentBid + 100;
        $b3 = $currentBid + 250;
        $curFmt = '$' . number_format($currentBid);
        $b1Fmt = '$' . number_format($b1);
        $b2Fmt = '$' . number_format($b2);
        $b3Fmt = '$' . number_format($b3);

        $historyHtml = '';
        $bids = is_array($lot['bids'] ?? null) ? $lot['bids'] : [];
        foreach ($bids as $b) {
            if (!is_array($b)) {
                continue;
            }
            $amt = '$' . number_format((int) ($b['amount'] ?? 0));
            $who = self::e((string) ($b['bidder'] ?? ''));
            $dev = self::e((string) ($b['device'] ?? 'Web'));
            $pop = !empty($b['popcorn']) ? ' <span class="z-badge z-badge-amber">+5m Popcorn</span>' : '';
            $historyHtml .= "<div class=\"bbl-bid-row\"><div><strong>{$who}</strong> <span class=\"z-badge\">{$dev}</span>{$pop}</div><strong class=\"z-tabular\">{$amt}</strong></div>";
        }

        $body = <<<HTML
        <section class="z-stack" data-bbl-lot-detail="{$lotId}">
          <div class="z-between">
            <a class="z-btn z-btn-outline z-btn-sm bbl-desktop-or-web-only" href="/">← Auctions</a>
            <div class="z-row">
              <span class="z-badge z-badge-primary">{$cat}</span>
              {$reserveBadge}
              <span class="z-badge">bbl.to/{$shortCode}</span>
            </div>
          </div>

          <article class="z-card bbl-lot-hero">
            <div class="bbl-hero-top">
              <div>
                <h1 class="bbl-h1" style="margin:0">{$domain}</h1>
                <p class="z-muted" style="margin:0.3rem 0 0">{$tagline}</p>
              </div>
              <button class="z-btn z-btn-outline z-btn-sm" type="button" data-bbl-watch="{$lotId}" data-kbn-haptic="selection">{$watchLabel}</button>
            </div>

            <div class="bbl-lot-metrics">
              <div>
                <span class="bbl-kpi-label">Current Bid</span>
                <strong class="bbl-big-price z-tabular" id="lot-price-{$lotId}">{$curFmt}</strong>
              </div>
              <div>
                <span class="bbl-kpi-label">Time Left (Popcorn)</span>
                <time class="z-countdown bbl-cd" id="lot-cd-{$lotId}" data-z-countdown="{$endsIso}" data-z-countdown-now="{$nowIso}" data-z-countdown-urgent="180">--:--</time>
              </div>
              <div>
                <span class="bbl-kpi-label">Bids / Leader</span>
                <strong class="z-tabular"><span id="lot-bids-{$lotId}">{$bidCount}</span> · <span id="lot-leader-{$lotId}">{$leader}</span></strong>
              </div>
              <div>
                <span class="bbl-kpi-label">Est. Valuation</span>
                <strong class="z-tabular">{$estVal}</strong>
              </div>
            </div>

            <div class="bbl-quick-bids">
              <button class="z-btn z-btn-primary" type="button" data-bbl-quick-bid="{$lotId}" data-amount="{$b1}" data-kbn-haptic="medium">Bid {$b1Fmt} (+$50)</button>
              <button class="z-btn" type="button" data-bbl-quick-bid="{$lotId}" data-amount="{$b2}" data-kbn-haptic="medium">Bid {$b2Fmt} (+$100)</button>
              <button class="z-btn" type="button" data-bbl-quick-bid="{$lotId}" data-amount="{$b3}" data-kbn-haptic="heavy">Bid {$b3Fmt} (+$250)</button>
            </div>

            <div class="z-row" style="margin-top:0.8rem">
              <a class="z-btn z-btn-outline" href="/lots/{$lotId}/bid" data-kbn-haptic="light">Custom Bid Sheet</a>
              <button class="z-btn z-btn-outline" type="button" data-kbn-share="https://bbl.to/{$shortCode}" data-kbn-share-title="Bid on {$domain} via BidByLink" data-kbn-haptic="light">Share bbl.to/{$shortCode}</button>
            </div>
            <p class="bbl-status-msg" id="bbl-bid-feedback" aria-live="polite"></p>
          </article>

          <article class="z-card z-stack-sm">
            <h2 class="bbl-h2">Recent Bid History</h2>
            <div class="z-stack-sm" id="bbl-lot-history">{$historyHtml}</div>
          </article>
        </section>
        HTML;

        return $this->page($req, $domain . ' — BidByLink', $body, 'auctions');
    }

    #[Get('/lots/{id:[0-9]+}/bid', name: 'lots.bid_sheet')]
    #[Native(phone: 'sheet', tablet: 'modal', desktop: 'modal', title: 'Place Custom Bid', pullToRefresh: false, snapshotCache: false)]
    public function bidSheet(string $id, Request $req): Response
    {
        $lotId = (int) $id;
        $lot = $this->store->findLot($lotId);
        if (null === $lot) {
            return Response::text('Lot not found', 404);
        }

        $domain = self::e((string) $lot['domain']);
        $currentBid = (int) $lot['current_bid'];
        $minBid = $currentBid + 50;
        $curFmt = '$' . number_format($currentBid);

        $body = <<<HTML
        <section class="z-card z-stack" data-bbl-sheet="true">
          <div>
            <span class="z-badge z-badge-primary">Native Bottom Sheet</span>
            <h1 class="bbl-h1" style="margin:0.4rem 0 0.2rem">Bid on {$domain}</h1>
            <p class="z-muted" style="margin:0">Current bid {$curFmt} · minimum next bid \${$minBid}. Bidding in the final 3 min extends the clock by +5m.</p>
          </div>
          <form class="z-stack-sm" data-bbl-sheet-form="{$lotId}" method="POST" action="/api/lots/{$lotId}/bid">
            <label class="z-label" for="bid-amount">Your Max Bid (USD)</label>
            <input class="z-input" id="bid-amount" name="amount" type="number" min="{$minBid}" step="50" value="{$minBid}" required>
            <label class="z-label" for="bid-handle">Bidder Handle</label>
            <input class="z-input" id="bid-handle" name="bidder" type="text" value="anthony.dev" maxlength="32" required>
            <p class="bbl-status-msg" id="bbl-sheet-feedback" aria-live="polite"></p>
            <button class="z-btn z-btn-primary" type="submit" data-kbn-haptic="heavy">Confirm Bid</button>
          </form>
        </section>
        HTML;

        return $this->page($req, 'Place Bid — ' . $domain, $body, 'auctions', isSheet: true);
    }

    #[Domain('bbl.to')]
    #[Get('/{code:[A-Za-z0-9_-]{3,32}}', name: 'short.resolve')]
    #[Native(phone: 'push', tablet: 'detail', desktop: 'replace', title: 'Short Link')]
    public function shortLink(string $code): Response
    {
        $lot = $this->store->findLotByShortCode($code);
        if (null === $lot) {
            return Response::redirect('/', 302);
        }

        return Response::redirect('/lots/' . (int) $lot['id'], 302);
    }

    #[Get('/scan-login', name: 'auth.qr')]
    #[NativeScreen(name: 'QrLoginScanner', title: 'Approve Sign-In')]
    public function scanLogin(Request $req): Response
    {
        $body = <<<'HTML'
        <section class="z-card z-stack-sm">
          <span class="z-badge z-badge-primary">Native Escape Hatch</span>
          <h1 class="bbl-h1">Cross-Device QR Login</h1>
          <p class="z-muted">On Android and iOS, tapping <code>/scan-login</code> mounts the pure-native <code>QrLoginScanner</code> Compose/SwiftUI screen directly from <code>NativeScreenRegistry</code>. On Desktop/Web, this HTML fallback renders cleanly.</p>
          <a class="z-btn z-btn-primary" href="/account">Back to Account</a>
        </section>
        HTML;

        return $this->page($req, 'QR Login — BidByLink', $body, 'account');
    }

    #[Post('/api/lots/{id:[0-9]+}/bid', name: 'api.lots.bid')]
    public function apiPlaceBid(string $id, Request $req): Response
    {
        $lotId = (int) $id;
        $ct = strtolower($req->getHeaderLine('Content-Type'));
        if (str_contains($ct, 'application/json')) {
            $data = $req->jsonBody();
        } else {
            $parsed = $req->getParsedBody();
            $data = is_array($parsed) ? $parsed : [];
        }

        $amount = (int) ($data['amount'] ?? 0);
        $bidder = is_string($data['bidder'] ?? null) ? $data['bidder'] : 'anthony.dev';
        $res = $this->store->placeBid($lotId, $amount, $bidder, $this->deviceLabel($req));

        if (!str_contains($ct, 'application/json') && !str_contains(strtolower($req->getHeaderLine('Accept')), 'application/json')) {
            return Response::redirect('/lots/' . $lotId, 303);
        }

        return Response::json($res, $res['ok'] ? 200 : 422);
    }

    #[Post('/api/lots/{id:[0-9]+}/watch', name: 'api.lots.watch')]
    public function apiToggleWatch(string $id): Response
    {
        return Response::json($this->store->toggleWatch((int) $id));
    }

    #[Post('/api/reset', name: 'api.reset')]
    public function apiReset(): Response
    {
        $this->store->reset();

        return Response::redirect('/', 303);
    }

    #[Get('/api/live-sync', name: 'api.live_sync')]
    public function apiLiveSync(): Response
    {
        $state = $this->store->state();
        $lotsSummary = [];
        $totalVol = 0;
        $totalBids = 0;
        foreach ($state['lots'] as $l) {
            $cur = (int) $l['current_bid'];
            $cnt = (int) $l['bid_count'];
            $totalVol += $cur;
            $totalBids += $cnt;
            $lotsSummary[(string) $l['id']] = [
                'current_bid' => $cur,
                'bid_count' => $cnt,
                'leader' => (string) $l['leader'],
                'ends_iso' => (string) $l['ends_iso'],
                'popcorn_count' => (int) ($l['popcorn_count'] ?? 0),
                'bids' => array_slice(is_array($l['bids'] ?? null) ? $l['bids'] : [], 0, 8),
            ];
        }

        return Response::json([
            'now_iso' => gmdate('Y-m-d\TH:i:s\Z'),
            'total_volume' => $totalVol,
            'total_bids' => $totalBids,
            'watchlist_count' => count($state['watchlist']),
            'lots' => $lotsSummary,
            'activity' => array_slice($state['activity'], 0, 15),
        ], 200, ['Cache-Control' => 'no-store']);
    }

    /** @param array<string, mixed> $lot */
    private function renderLotCard(array $lot, bool $isWatched): string
    {
        $id = (int) $lot['id'];
        $domain = self::e((string) $lot['domain']);
        $shortCode = self::e((string) $lot['short_code']);
        $tagline = self::e((string) $lot['tagline']);
        $cat = self::e((string) $lot['category']);
        $currentBid = (int) $lot['current_bid'];
        $nextBid = $currentBid + 50;
        $bidCount = (int) $lot['bid_count'];
        $leader = self::e((string) $lot['leader']);
        $endsIso = self::e((string) $lot['ends_iso']);
        $nowIso = gmdate('Y-m-d\TH:i:s\Z');
        $curFmt = '$' . number_format($currentBid);
        $nextFmt = '$' . number_format($nextBid);
        $star = $isWatched ? '★' : '☆';
        $watchClass = $isWatched ? ' is-watched' : '';

        return <<<HTML
        <article class="z-card bbl-lot-card" data-bbl-lot-card="{$id}">
          <div class="z-between">
            <div class="z-row">
              <span class="z-badge z-badge-primary">{$cat}</span>
              <time class="z-countdown" id="card-cd-{$id}" data-z-countdown="{$endsIso}" data-z-countdown-now="{$nowIso}" data-z-countdown-urgent="180">--:--</time>
            </div>
            <button class="bbl-star{$watchClass}" type="button" aria-label="Toggle watchlist" data-bbl-watch="{$id}" data-kbn-haptic="selection">{$star}</button>
          </div>
          <a class="bbl-lot-link" href="/lots/{$id}" data-kbn-haptic="light">
            <h2 class="bbl-domain">{$domain}</h2>
            <p class="z-muted bbl-tagline">{$tagline}</p>
          </a>
          <div class="bbl-card-meta">
            <div>
              <span class="bbl-kpi-label">Current Bid</span>
              <strong class="bbl-price z-tabular" id="card-price-{$id}">{$curFmt}</strong>
            </div>
            <div style="text-align:right">
              <span class="bbl-kpi-label">Bids · Leader</span>
              <div class="z-muted z-tabular"><span id="card-bids-{$id}">{$bidCount}</span> · <span id="card-leader-{$id}">{$leader}</span></div>
            </div>
          </div>
          <div class="bbl-card-actions">
            <button class="z-btn z-btn-primary z-btn-sm" type="button" data-bbl-quick-bid="{$id}" data-amount="{$nextBid}" data-kbn-haptic="medium">Quick Bid {$nextFmt}</button>
            <a class="z-btn z-btn-outline z-btn-sm" href="/lots/{$id}" data-kbn-haptic="light">Details</a>
            <button class="z-btn z-btn-ghost z-btn-sm" type="button" data-kbn-share="https://bbl.to/{$shortCode}" data-kbn-share-title="{$domain} on BidByLink" data-kbn-haptic="light">Share</button>
          </div>
        </article>
        HTML;
    }

    private function page(Request $req, string $title, string $body, string $activeTab, bool $isSheet = false): Response
    {
        $platform = self::e((string) ($req->getAttribute('kibanno.platform') ?? 'web'));
        $ff = self::e((string) ($req->getAttribute('kibanno.form_factor') ?? 'web'));
        $chrome = self::e((string) ($req->getAttribute('kibanno.chrome') ?? 'web'));
        $safeTitle = self::e($title);
        $nav = '';
        $sidebar = '';
        if (!$isSheet) {
            $tabs = [
                'auctions' => ['/', 'Auctions', 'Ctrl+1'],
                'watchlist' => ['/watchlist', 'Watchlist', 'Ctrl+2'],
                'activity' => ['/activity', 'Activity', 'Ctrl+3'],
                'account' => ['/account', 'Account', 'Ctrl+4'],
            ];
            $links = '';
            $sideLinks = '';
            foreach ($tabs as $key => [$href, $label, $shortcut]) {
                $cls = $key === $activeTab ? ' is-active' : '';
                $links .= "<a class=\"bbl-nav-link{$cls}\" href=\"{$href}\">{$label}</a>";
                $sideLinks .= "<a class=\"bbl-side-link{$cls}\" href=\"{$href}\"><span>{$label}</span><kbd>{$shortcut}</kbd></a>";
            }
            $nav = <<<HTML
            <header class="bbl-web-nav z-web-only">
              <a class="bbl-brand" href="/"><span class="bbl-logo">B</span><strong>BidByLink</strong></a>
              <nav class="bbl-nav-links">{$links}</nav>
            </header>
            HTML;
            $sidebar = <<<HTML
            <aside class="bbl-desktop-sidebar" aria-label="Primary navigation">
              <a class="bbl-brand bbl-side-brand" href="/"><span class="bbl-logo">B</span><div><strong>BidByLink</strong><small>Live Auctions</small></div></a>
              <nav class="bbl-side-nav">{$sideLinks}</nav>
              <div class="bbl-side-footer">
                <span class="z-badge z-badge-emerald"><span class="z-badge-dot"></span>Live Sync Ready</span>
                <small class="z-muted">Kongono · Zokeibi · Kibanno</small>
              </div>
            </aside>
            HTML;
        }

        $html = <<<HTML
<!doctype html>
<html lang="en" data-theme="sumi" data-kibanno-platform="{$platform}" data-kibanno-form-factor="{$ff}" data-kibanno-chrome="{$chrome}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <title>{$safeTitle}</title>
  <link rel="stylesheet" href="/assets/zokeibi.min.css">
  <link rel="stylesheet" href="/assets/bidbylink.css">
</head>
<body>
  {$nav}
  <div class="bbl-shell-layout">
    {$sidebar}
    <main class="bbl-main z-safe-pad">
      {$body}
    </main>
  </div>
  <div class="bbl-toast" id="bbl-toast" role="status" aria-live="polite" hidden></div>
  <script src="/_kibanno/bridge.js" defer></script>
  <script src="/assets/zokeibi-runtime.js" defer></script>
  <script src="/assets/bidbylink.js" defer></script>
</body>
</html>
HTML;

        return Response::html($html, 200, [
            'Content-Security-Policy' => "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'",
            'X-Content-Type-Options' => 'nosniff',
        ]);
    }

    private function deviceLabel(Request $req): string
    {
        $platform = (string) ($req->getAttribute('kibanno.platform') ?? 'web');
        $ff = (string) ($req->getAttribute('kibanno.form_factor') ?? 'web');
        if ('web' === $platform) {
            return 'Web';
        }
        $pLabel = match ($platform) {
            'ios' => 'iOS',
            'android' => 'Android',
            'windows' => 'Windows',
            'macos' => 'macOS',
            'linux' => 'Linux',
            default => ucfirst($platform),
        };

        return $pLabel . ' · ' . ucfirst($ff);
    }

    private static function e(string $value): string
    {
        return htmlspecialchars($value, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
    }
}
