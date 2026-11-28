<?php

declare(strict_types=1);

namespace Kongono\Kibanno\Attributes;

use Attribute;

/**
 * Binds a route to a pure-native SwiftUI / Jetpack Compose screen escape hatch on mobile/tablet.
 */
#[Attribute(Attribute::TARGET_METHOD)]
final readonly class NativeScreen
{
    public function __construct(
        public string $name,
        public string $phone = 'native',
        public string $tablet = 'native',
        public string $desktop = 'modal',
        public ?string $title = null,
    ) {}
}
