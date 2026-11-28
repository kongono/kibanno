<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Push;

use InvalidArgumentException;

final readonly class PushMessage
{
    /** @param array<string, string|int|bool> $data */
    public function __construct(
        public string $title,
        public string $body,
        public ?string $url = null,
        public ?int $badge = null,
        public string $sound = 'default',
        public ?string $category = null,
        public array $data = [],
        public int $ttlSeconds = 3600,
        public ?string $collapseId = null,
    ) {
        if ('' === trim($this->title)) {
            throw new InvalidArgumentException('PushMessage title cannot be empty.');
        }
        if ($this->ttlSeconds < 0) {
            throw new InvalidArgumentException('PushMessage ttlSeconds must be >= 0.');
        }
        if (null !== $this->url) {
            $trimmed = trim($this->url);
            $validRelative = str_starts_with($trimmed, '/');
            $validHttps = str_starts_with(strtolower($trimmed), 'https://');
            if (!$validRelative && !$validHttps) {
                throw new InvalidArgumentException('PushMessage url must be a root-relative path or https:// URL.');
            }
        }
    }
}
