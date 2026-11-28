<?php

declare(strict_types=1);

namespace Kongono\Kibanno;

use Closure;
use Kongono\Http\Routing\Route;
use Kongono\Http\Routing\Router;
use Kongono\Kibanno\Attributes\Native;
use Kongono\Kibanno\Attributes\NativeScreen;
use Kongono\Kibanno\Attributes\NativeTab;
use ReflectionClass;

/**
 * Exports Kibanno Protocol v1 manifests (`/.well-known/kibanno.json`),
 * Apple Universal Links (`/.well-known/apple-app-site-association`),
 * and Android App Links (`/.well-known/assetlinks.json`) directly from a Kongono Router.
 */
final readonly class KibannoManifestExporter
{
    public const int PROTOCOL_VERSION = 1;

    /**
     * Build the full Protocol v1 manifest array, merging static config with reflected Router attributes.
     *
     * @return array<string, mixed>
     */
    public function exportManifest(KibannoConfig $config, ?Router $router = null): array
    {
        $tabs = $config->tabs;
        $routes = $config->routes;

        if (null !== $router) {
            [$reflectedTabs, $reflectedRoutes] = $this->reflectRouter($router);
            $seenTabIds = [];
            foreach ($tabs as $existingTab) {
                $seenTabIds[$existingTab['id']] = true;
            }
            foreach ($reflectedTabs as $tab) {
                if (!isset($seenTabIds[$tab['id']])) {
                    $tabs[] = $tab;
                    $seenTabIds[$tab['id']] = true;
                }
            }
            foreach ($reflectedRoutes as $routeRule) {
                $routes[] = $routeRule;
            }
        }

        $app = [
            'id' => $config->appId,
            'name' => $config->appName,
            'version' => $config->version,
            'start_url' => $config->startUrl,
            'color_scheme' => $config->colorScheme,
        ];
        if (null !== $config->themeColor) {
            $app['theme_color'] = $config->themeColor;
        }
        if (null !== $config->backgroundColor) {
            $app['background_color'] = $config->backgroundColor;
        }

        $deepLinks = [
            'android_sha256_fingerprints' => $config->androidSha256Fingerprints,
            'paths' => $config->deepLinkPaths,
        ];
        if (null !== $config->appleTeamId) {
            $deepLinks['apple_team_id'] = $config->appleTeamId;
        }

        return [
            'protocol' => self::PROTOCOL_VERSION,
            'app' => $app,
            'origins' => array_values(array_unique($config->origins)),
            'capabilities' => array_values(array_unique($config->capabilities)),
            'navigation' => [
                'phone' => $config->phoneChrome,
                'tablet' => $config->tabletChrome,
                'desktop' => $config->desktopChrome,
                'tabs' => $tabs,
            ],
            'routes' => $routes,
            'vault' => [
                'enabled' => $config->vaultEnabled,
                'assets' => $config->vaultAssets,
            ],
            'deep_links' => $deepLinks,
            'desktop' => [
                'width' => $config->desktopWidth,
                'height' => $config->desktopHeight,
                'min_width' => $config->desktopMinWidth,
                'min_height' => $config->desktopMinHeight,
                'tray' => $config->desktopTray,
                'single_instance' => $config->desktopSingleInstance,
            ],
        ];
    }

    /**
     * Build Apple Universal Links (`/.well-known/apple-app-site-association`) payload.
     *
     * @return array<string, mixed>|null
     */
    public function exportAppleAppSiteAssociation(KibannoConfig $config): ?array
    {
        if (null === $config->appleTeamId || '' === trim($config->appleTeamId)) {
            return null;
        }

        $components = array_map(
            static fn(string $path): array => ['/' => $path],
            [] !== $config->deepLinkPaths ? $config->deepLinkPaths : ['/*'],
        );

        return [
            'applinks' => [
                'details' => [
                    [
                        'appIDs' => [$config->appleTeamId . '.' . $config->appId],
                        'components' => $components,
                    ],
                ],
            ],
            'webcredentials' => [
                'apps' => [$config->appleTeamId . '.' . $config->appId],
            ],
        ];
    }

    /**
     * Build Android App Links (`/.well-known/assetlinks.json`) payload.
     *
     * @return list<array<string, mixed>>|null
     */
    public function exportAndroidAssetLinks(KibannoConfig $config): ?array
    {
        if ([] === $config->androidSha256Fingerprints) {
            return null;
        }

        return [
            [
                'relation' => [
                    'delegate_permission/common.handle_all_urls',
                    'delegate_permission/common.get_login_creds',
                ],
                'target' => [
                    'namespace' => 'android_app',
                    'package_name' => $config->appId,
                    'sha256_cert_fingerprints' => $config->androidSha256Fingerprints,
                ],
            ],
        ];
    }

    /**
     * @return array{
     *     0: list<array{id: string, label: string, path: string, icon: string, badge_endpoint?: string}>,
     *     1: list<array<string, mixed>>
     * }
     */
    private function reflectRouter(Router $router): array
    {
        /** @var list<array{order: int, tab: array{id: string, label: string, path: string, icon: string, badge_endpoint?: string}}> $sortableTabs */
        $sortableTabs = [];
        /** @var list<array<string, mixed>> $routes */
        $routes = [];

        foreach ($router->routes() as $route) {
            $handler = $route->handler;
            if ($handler instanceof Closure) {
                continue;
            }
            [$className, $methodName] = $handler;
            if (!class_exists($className)) {
                continue;
            }
            $refClass = new ReflectionClass($className);
            if (!$refClass->hasMethod($methodName)) {
                continue;
            }
            $refMethod = $refClass->getMethod($methodName);

            foreach ($refMethod->getAttributes(NativeTab::class) as $tabAttr) {
                $tab = $tabAttr->newInstance();
                $entry = [
                    'id' => $tab->id,
                    'label' => $tab->label,
                    'path' => $route->path,
                    'icon' => $tab->icon,
                ];
                if (null !== $tab->badgeEndpoint) {
                    $entry['badge_endpoint'] = $tab->badgeEndpoint;
                }
                $sortableTabs[] = ['order' => $tab->order, 'tab' => $entry];
            }

            $screenAttrs = $refMethod->getAttributes(NativeScreen::class);
            if ([] !== $screenAttrs) {
                $screen = $screenAttrs[0]->newInstance();
                $routes[] = $this->buildRouteRule(
                    route: $route,
                    phone: $screen->phone,
                    tablet: $screen->tablet,
                    desktop: $screen->desktop,
                    title: $screen->title,
                    pullToRefresh: false,
                    snapshotCache: false,
                    nativeScreen: $screen->name,
                );
                continue;
            }

            $methodNative = $refMethod->getAttributes(Native::class);
            $classNative = $refClass->getAttributes(Native::class);
            $nativeAttr = $methodNative[0] ?? $classNative[0] ?? null;
            if (null !== $nativeAttr) {
                $native = $nativeAttr->newInstance();
                $routes[] = $this->buildRouteRule(
                    route: $route,
                    phone: $native->phone,
                    tablet: $native->tablet,
                    desktop: $native->desktop,
                    title: $native->title,
                    pullToRefresh: $native->pullToRefresh,
                    snapshotCache: $native->snapshotCache,
                    nativeScreen: $native->nativeScreen,
                );
            }
        }

        usort(
            $sortableTabs,
            static fn(array $a, array $b): int => $a['order'] <=> $b['order'],
        );

        $tabs = array_map(
            static fn(array $row): array => $row['tab'],
            $sortableTabs,
        );

        return [$tabs, $routes];
    }

    /** @return array<string, mixed> */
    private function buildRouteRule(
        Route $route,
        string $phone,
        string $tablet,
        string $desktop,
        ?string $title,
        bool $pullToRefresh,
        bool $snapshotCache,
        ?string $nativeScreen,
    ): array {
        $rule = [
            'pattern' => $route->path,
            'phone' => $phone,
            'tablet' => $tablet,
            'desktop' => $desktop,
            'pull_to_refresh' => $pullToRefresh,
            'snapshot_cache' => $snapshotCache,
        ];
        if (null !== $route->routeDomain()) {
            $rule['host'] = $route->routeDomain();
        }
        if (null !== $nativeScreen) {
            $rule['native_screen'] = $nativeScreen;
        }
        if (null !== $title) {
            $rule['title'] = $title;
        }

        return $rule;
    }
}
