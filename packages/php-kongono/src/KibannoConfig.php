<?php

declare(strict_types=1);

namespace Kongono\Kibanno;

/**
 * Immutable configuration for a Kibanno Protocol v1 app served by Kongono.
 */
final readonly class KibannoConfig
{
    /**
     * @param list<string>                                                                             $origins
     * @param list<string>                                                                             $capabilities
     * @param list<array{id: string, label: string, path: string, icon: string, badge_endpoint?: string}> $tabs
     * @param list<array{
     *     pattern: string,
     *     host?: string,
     *     phone?: string,
     *     tablet?: string,
     *     desktop?: string,
     *     native_screen?: string,
     *     title?: string,
     *     pull_to_refresh?: bool,
     *     snapshot_cache?: bool
     * }>                                                                                              $routes
     * @param list<array{url_path: string, local_file: string, sha384: string, content_type: string}>  $vaultAssets
     * @param list<string>                                                                             $androidSha256Fingerprints
     * @param list<string>                                                                             $deepLinkPaths
     */
    public function __construct(
        public string $appId,
        public string $appName,
        public string $startUrl,
        public array $origins,
        public array $capabilities = [
            'navigation',
            'haptics',
            'keychain',
            'share',
            'device',
            'network',
            'desktop.tray',
            'desktop.window',
            'desktop.notifications',
        ],
        public string $version = '0.1.0',
        public string $phoneChrome = 'bottom_tabs',
        public string $tabletChrome = 'rail',
        public string $desktopChrome = 'sidebar',
        public array $tabs = [],
        public array $routes = [],
        public bool $vaultEnabled = true,
        public array $vaultAssets = [],
        public ?string $appleTeamId = null,
        public array $androidSha256Fingerprints = [],
        public array $deepLinkPaths = ['/*'],
        public ?string $themeColor = '#4f46e5',
        public ?string $backgroundColor = '#0b1020',
        public string $colorScheme = 'system',
        public int $desktopWidth = 1280,
        public int $desktopHeight = 820,
        public int $desktopMinWidth = 760,
        public int $desktopMinHeight = 540,
        public bool $desktopTray = false,
        public bool $desktopSingleInstance = true,
    ) {}
}
