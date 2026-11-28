<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Attributes;

use Attribute;

/**
 * Promotes a controller route to a first-class native tab (Phone bottom bar / Tablet rail / Desktop sidebar).
 */
#[Attribute(Attribute::TARGET_METHOD)]
final readonly class NativeTab
{
    public function __construct(
        public string $id,
        public string $label,
        public string $icon = 'circle',
        public int $order = 100,
        public ?string $badgeEndpoint = null,
    ) {}
}
