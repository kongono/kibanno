<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Attributes;

use Attribute;

/**
 * Declares tri-form-factor native presentation rules for a Kongono controller action or class.
 */
#[Attribute(Attribute::TARGET_METHOD | Attribute::TARGET_CLASS)]
final readonly class Native
{
    public function __construct(
        public string $phone = 'push',
        public string $tablet = 'push',
        public string $desktop = 'replace',
        public ?string $title = null,
        public bool $pullToRefresh = true,
        public bool $snapshotCache = true,
        public ?string $nativeScreen = null,
    ) {}
}
