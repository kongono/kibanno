<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

final readonly class PushHttpResponse
{
    /** @param array<string, string> $headers */
    public function __construct(
        public int $statusCode,
        public string $body,
        public array $headers = [],
    ) {}
}
