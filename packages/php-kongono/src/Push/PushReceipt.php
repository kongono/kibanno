<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

/**
 * Nondisclosing delivery receipt. Never embeds raw auth keys or private JWT tokens.
 */
final readonly class PushReceipt
{
    public function __construct(
        public bool $ok,
        public PushChannel $channel,
        public int $statusCode,
        public ?string $providerMessageId = null,
        public bool $shouldUnregister = false,
        public ?string $safeError = null,
    ) {}
}
