<?php

declare(strict_types=1);

namespace BidByLink;

use RuntimeException;

/**
 * Atomic, flock()-safe JSON store so Phone, Tablet, and Desktop share real persistent
 * auction state (bids, popcorn deadline extensions, watchlist, and activity feed)
 * with zero external database setup required.
 */
final readonly class AuctionStore
{
    public function __construct(
        private string $filePath,
    ) {}

    /** @return array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>} */
    public function state(): array
    {
        return $this->withLock(static fn(array $data): array => [$data, false]);
    }

    /** @return array<string, mixed>|null */
    public function findLot(int $id): ?array
    {
        $state = $this->state();
        foreach ($state['lots'] as $lot) {
            if (($lot['id'] ?? 0) === $id) {
                return $lot;
            }
        }

        return null;
    }

    /** @return array<string, mixed>|null */
    public function findLotByShortCode(string $code): ?array
    {
        $needle = strtolower(trim($code));
        $state = $this->state();
        foreach ($state['lots'] as $lot) {
            if (strtolower((string) ($lot['short_code'] ?? '')) === $needle) {
                return $lot;
            }
        }

        return null;
    }

    /**
     * Place a validated bid with automatic Popcorn Bidding (+5 min extension in final 2 min).
     *
     * @return array{ok: bool, error?: string, lot?: array<string, mixed>, popcorn_extended?: bool}
     */
    public function placeBid(int $lotId, int $amount, string $bidder, string $deviceLabel): array
    {
        $result = ['ok' => false, 'error' => 'Lot not found.'];
        $cleanBidder = trim($bidder);
        if ('' === $cleanBidder) {
            $cleanBidder = 'you';
        }
        $cleanDevice = '' !== trim($deviceLabel) ? trim($deviceLabel) : 'Web';

        $this->withLock(static function (array $data) use ($lotId, $amount, $cleanBidder, $cleanDevice, &$result): array {
            $now = time();
            foreach ($data['lots'] as $idx => $lot) {
                if (($lot['id'] ?? 0) !== $lotId) {
                    continue;
                }
                $current = (int) ($lot['current_bid'] ?? 0);
                $minNext = $current + 50;
                if ($amount < $minNext) {
                    $result = ['ok' => false, 'error' => sprintf('Minimum bid is $%s.', number_format($minNext))];

                    return [$data, false];
                }

                $endsAt = (int) ($lot['ends_at'] ?? ($now + 600));
                if ($endsAt < $now) {
                    // Demo convenience: revive ended auction automatically so users can keep testing
                    $endsAt = $now + 300;
                }

                $popcorn = false;
                if (($endsAt - $now) <= 180) {
                    $endsAt += 300;
                    $popcorn = true;
                }

                $bidEntry = [
                    'amount' => $amount,
                    'bidder' => $cleanBidder,
                    'device' => $cleanDevice,
                    'popcorn' => $popcorn,
                    'at' => gmdate('c', $now),
                ];

                $lot['current_bid'] = $amount;
                $lot['bid_count'] = ((int) ($lot['bid_count'] ?? 0)) + 1;
                $lot['leader'] = $cleanBidder;
                $lot['ends_at'] = $endsAt;
                $lot['ends_iso'] = gmdate('Y-m-d\TH:i:s\Z', $endsAt);
                $lot['popcorn_count'] = ((int) ($lot['popcorn_count'] ?? 0)) + ($popcorn ? 1 : 0);

                $history = is_array($lot['bids'] ?? null) ? $lot['bids'] : [];
                array_unshift($history, $bidEntry);
                $lot['bids'] = array_slice($history, 0, 25);
                $data['lots'][$idx] = $lot;

                $activityItem = [
                    'id' => bin2hex(random_bytes(4)),
                    'lot_id' => $lotId,
                    'domain' => (string) ($lot['domain'] ?? ''),
                    'amount' => $amount,
                    'bidder' => $cleanBidder,
                    'device' => $cleanDevice,
                    'popcorn' => $popcorn,
                    'at' => gmdate('c', $now),
                ];
                array_unshift($data['activity'], $activityItem);
                $data['activity'] = array_slice($data['activity'], 0, 40);

                if (!in_array($lotId, $data['watchlist'], true)) {
                    $data['watchlist'][] = $lotId;
                }

                $result = ['ok' => true, 'lot' => $lot, 'popcorn_extended' => $popcorn];

                return [$data, true];
            }

            return [$data, false];
        });

        return $result;
    }

    /** @return array{watched: bool, count: int} */
    public function toggleWatch(int $lotId): array
    {
        $watched = false;
        $count = 0;

        $this->withLock(static function (array $data) use ($lotId, &$watched, &$count): array {
            $list = array_values(array_map('intval', $data['watchlist']));
            if (in_array($lotId, $list, true)) {
                $list = array_values(array_filter($list, static fn(int $id): bool => $id !== $lotId));
                $watched = false;
            } else {
                $list[] = $lotId;
                $watched = true;
            }
            $data['watchlist'] = $list;
            $count = count($list);

            return [$data, true];
        });

        return ['watched' => $watched, 'count' => $count];
    }

    public function reset(): void
    {
        $this->withLock(fn(array $_ignored): array => [$this->seedData(), true]);
    }

    /**
     * @param callable(array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>}): array{0: array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>}, 1: bool} $fn
     * @return array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>}
     */
    private function withLock(callable $fn): array
    {
        $dir = dirname($this->filePath);
        if (!is_dir($dir) && !mkdir($dir, 0o775, true) && !is_dir($dir)) {
            throw new RuntimeException('Unable to create storage directory: ' . $dir);
        }

        $fp = fopen($this->filePath, 'c+');
        if (false === $fp) {
            throw new RuntimeException('Unable to open store file: ' . $this->filePath);
        }

        try {
            flock($fp, LOCK_EX);
            rewind($fp);
            $raw = stream_get_contents($fp);
            $decoded = is_string($raw) && '' !== trim($raw) ? json_decode($raw, true) : null;
            if (!is_array($decoded) || !isset($decoded['lots']) || !is_array($decoded['lots'])) {
                $state = $this->seedData();
                $dirty = true;
            } else {
                /** @var array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>} $state */
                $state = $decoded;
                $dirty = false;
            }

            // Refresh any expired demo countdowns so live ticking always works during testing
            $now = time();
            foreach ($state['lots'] as $idx => $lot) {
                $ends = (int) ($lot['ends_at'] ?? 0);
                if ($ends <= $now + 15) {
                    $newEnd = $now + 240 + ($idx * 180);
                    $state['lots'][$idx]['ends_at'] = $newEnd;
                    $state['lots'][$idx]['ends_iso'] = gmdate('Y-m-d\TH:i:s\Z', $newEnd);
                    $dirty = true;
                }
            }

            [$updated, $mutated] = $fn($state);
            if ($dirty || $mutated) {
                rewind($fp);
                ftruncate($fp, 0);
                fwrite($fp, json_encode($updated, JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));
                fflush($fp);
            }

            return $updated;
        } finally {
            flock($fp, LOCK_UN);
            fclose($fp);
        }
    }

    /** @return array{lots: list<array<string, mixed>>, watchlist: list<int>, activity: list<array<string, mixed>>} */
    private function seedData(): array
    {
        $now = time();
        $lots = [
            [
                'id' => 42,
                'domain' => 'kibanno.dev',
                'short_code' => 'kbn42',
                'category' => 'Framework',
                'tagline' => 'Zero-legacy cross-platform native shell brand domain.',
                'est_value' => 14500,
                'reserve_met' => true,
                'current_bid' => 4250,
                'bid_count' => 18,
                'leader' => 'sato.vc',
                'ends_at' => $now + 165, // Under 3 min — perfect to test Popcorn Bidding!
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 165),
                'popcorn_count' => 1,
                'bids' => [
                    ['amount' => 4250, 'bidder' => 'sato.vc', 'device' => 'iOS · Phone', 'popcorn' => true, 'at' => gmdate('c', $now - 45)],
                    ['amount' => 4100, 'bidder' => 'mira.labs', 'device' => 'Windows · Desktop', 'popcorn' => false, 'at' => gmdate('c', $now - 140)],
                    ['amount' => 3900, 'bidder' => 'sato.vc', 'device' => 'iOS · Phone', 'popcorn' => false, 'at' => gmdate('c', $now - 310)],
                ],
            ],
            [
                'id' => 88,
                'domain' => 'kongono.io',
                'short_code' => 'kgn88',
                'category' => 'DevTools',
                'tagline' => 'Category-defining PHP 8.5+ developer infrastructure brand.',
                'est_value' => 28000,
                'reserve_met' => true,
                'current_bid' => 9800,
                'bid_count' => 41,
                'leader' => 'apex.domains',
                'ends_at' => $now + 640,
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 640),
                'popcorn_count' => 2,
                'bids' => [
                    ['amount' => 9800, 'bidder' => 'apex.domains', 'device' => 'macOS · Desktop', 'popcorn' => false, 'at' => gmdate('c', $now - 90)],
                    ['amount' => 9500, 'bidder' => 'northstar', 'device' => 'Android · Tablet', 'popcorn' => false, 'at' => gmdate('c', $now - 260)],
                ],
            ],
            [
                'id' => 19,
                'domain' => 'zokeibi.ai',
                'short_code' => 'zkb19',
                'category' => 'AI',
                'tagline' => 'Perceptual OKLCH design-system & generative UI brand.',
                'est_value' => 19200,
                'reserve_met' => true,
                'current_bid' => 6400,
                'bid_count' => 27,
                'leader' => 'kuro.studio',
                'ends_at' => $now + 1320,
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 1320),
                'popcorn_count' => 0,
                'bids' => [
                    ['amount' => 6400, 'bidder' => 'kuro.studio', 'device' => 'iPadOS · Tablet', 'popcorn' => false, 'at' => gmdate('c', $now - 210)],
                ],
            ],
            [
                'id' => 7,
                'domain' => 'bbl.to',
                'short_code' => 'bbl07',
                'category' => 'Short 3L',
                'tagline' => 'Ultra-short branded link domain for instant SMS & QR bidding.',
                'est_value' => 11800,
                'reserve_met' => true,
                'current_bid' => 3150,
                'bid_count' => 14,
                'leader' => 'linkcraft',
                'ends_at' => $now + 2450,
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 2450),
                'popcorn_count' => 0,
                'bids' => [
                    ['amount' => 3150, 'bidder' => 'linkcraft', 'device' => 'Android · Phone', 'popcorn' => false, 'at' => gmdate('c', $now - 420)],
                ],
            ],
            [
                'id' => 55,
                'domain' => 'php85.dev',
                'short_code' => 'p8501',
                'category' => 'DevTools',
                'tagline' => 'Clean developer hub for zero-legacy PHP 8.5 runtimes.',
                'est_value' => 7900,
                'reserve_met' => false,
                'current_bid' => 1850,
                'bid_count' => 9,
                'leader' => 'jit.works',
                'ends_at' => $now + 3900,
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 3900),
                'popcorn_count' => 0,
                'bids' => [
                    ['amount' => 1850, 'bidder' => 'jit.works', 'device' => 'Linux · Desktop', 'popcorn' => false, 'at' => gmdate('c', $now - 680)],
                ],
            ],
            [
                'id' => 63,
                'domain' => 'forge.sh',
                'short_code' => 'frg55',
                'category' => 'AI',
                'tagline' => 'Premium 5-letter .sh domain for autonomous build agents.',
                'est_value' => 24000,
                'reserve_met' => true,
                'current_bid' => 7600,
                'bid_count' => 33,
                'leader' => 'vanguard',
                'ends_at' => $now + 5100,
                'ends_iso' => gmdate('Y-m-d\TH:i:s\Z', $now + 5100),
                'popcorn_count' => 1,
                'bids' => [
                    ['amount' => 7600, 'bidder' => 'vanguard', 'device' => 'Windows · Desktop', 'popcorn' => false, 'at' => gmdate('c', $now - 900)],
                ],
            ],
        ];

        $activity = [
            ['id' => 'seed1', 'lot_id' => 42, 'domain' => 'kibanno.dev', 'amount' => 4250, 'bidder' => 'sato.vc', 'device' => 'iOS · Phone', 'popcorn' => true, 'at' => gmdate('c', $now - 45)],
            ['id' => 'seed2', 'lot_id' => 88, 'domain' => 'kongono.io', 'amount' => 9800, 'bidder' => 'apex.domains', 'device' => 'macOS · Desktop', 'popcorn' => false, 'at' => gmdate('c', $now - 90)],
            ['id' => 'seed3', 'lot_id' => 19, 'domain' => 'zokeibi.ai', 'amount' => 6400, 'bidder' => 'kuro.studio', 'device' => 'iPadOS · Tablet', 'popcorn' => false, 'at' => gmdate('c', $now - 210)],
            ['id' => 'seed4', 'lot_id' => 7, 'domain' => 'bbl.to', 'amount' => 3150, 'bidder' => 'linkcraft', 'device' => 'Android · Phone', 'popcorn' => false, 'at' => gmdate('c', $now - 420)],
        ];

        return [
            'lots' => $lots,
            'watchlist' => [42, 88],
            'activity' => $activity,
        ];
    }
}
