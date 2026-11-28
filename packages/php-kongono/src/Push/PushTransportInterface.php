<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

interface PushTransportInterface
{
    /** @param array<string, string> $headers */
    public function post(
        string $url,
        array $headers,
        string $body,
        bool $http2 = false,
        int $timeoutSeconds = 10,
    ): PushHttpResponse;
}
