<?php

declare(strict_types=1);

namespace Kongono\Kibanno;

use Kongono\Http\Response;
use Kongono\Http\Routing\Router;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\ServerRequestInterface;
use Psr\Http\Server\MiddlewareInterface;
use Psr\Http\Server\RequestHandlerInterface;

/**
 * Zero-config PSR-15 / Kongono middleware serving:
 *  - `/.well-known/kibanno.json` (Protocol v1 manifest with ETag)
 *  - `/.well-known/apple-app-site-association` (Apple Universal Links)
 *  - `/.well-known/assetlinks.json` (Android App Links)
 *  - `/_kibanno/bridge.js` (strict-CSP, zero-npm client bridge runtime)
 *
 * Also tags incoming requests from Kibanno shells with normalized attributes:
 *  - `kibanno.native` (bool)
 *  - `kibanno.platform` (`ios`|`android`|`windows`|`macos`|`linux`|`web`)
 *  - `kibanno.form_factor` (`phone`|`tablet`|`desktop`|`web`)
 *  - `kibanno.chrome` (`native`|`web`)
 */
final readonly class KibannoMiddleware implements MiddlewareInterface
{
    private const array ALLOWED_PLATFORMS = ['ios', 'android', 'windows', 'macos', 'linux', 'web'];
    private const array ALLOWED_FORM_FACTORS = ['phone', 'tablet', 'desktop', 'web'];
    private const array ALLOWED_CHROME = ['native', 'web'];

    public function __construct(
        private KibannoConfig $config,
        private ?Router $router = null,
        private KibannoManifestExporter $exporter = new KibannoManifestExporter(),
    ) {}

    public function process(ServerRequestInterface $request, RequestHandlerInterface $handler): ResponseInterface
    {
        $method = strtoupper($request->getMethod());
        $path = $request->getUri()->getPath();

        if ('GET' === $method || 'HEAD' === $method) {
            if ('/.well-known/kibanno.json' === $path) {
                $manifest = $this->exporter->exportManifest($this->config, $this->router);
                $json = json_encode($manifest, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
                $etag = '"' . substr(hash('sha256', $json), 0, 16) . '"';

                if (trim($request->getHeaderLine('If-None-Match')) === $etag) {
                    return new Response(statusCode: 304, headers: [
                        'ETag' => $etag,
                        'Cache-Control' => 'public, max-age=60',
                        'X-Content-Type-Options' => 'nosniff',
                    ]);
                }

                return Response::text('HEAD' === $method ? '' : $json, 200, [
                    'Content-Type' => 'application/json; charset=utf-8',
                    'ETag' => $etag,
                    'Cache-Control' => 'public, max-age=60',
                    'X-Content-Type-Options' => 'nosniff',
                ]);
            }

            if ('/.well-known/apple-app-site-association' === $path) {
                $aasa = $this->exporter->exportAppleAppSiteAssociation($this->config);
                if (null !== $aasa) {
                    $json = json_encode($aasa, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);

                    return Response::text('HEAD' === $method ? '' : $json, 200, [
                        'Content-Type' => 'application/json; charset=utf-8',
                        'Cache-Control' => 'public, max-age=3600',
                        'X-Content-Type-Options' => 'nosniff',
                    ]);
                }
            }

            if ('/.well-known/assetlinks.json' === $path) {
                $links = $this->exporter->exportAndroidAssetLinks($this->config);
                if (null !== $links) {
                    $json = json_encode($links, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);

                    return Response::text('HEAD' === $method ? '' : $json, 200, [
                        'Content-Type' => 'application/json; charset=utf-8',
                        'Cache-Control' => 'public, max-age=3600',
                        'X-Content-Type-Options' => 'nosniff',
                    ]);
                }
            }

            if ('/_kibanno/bridge.js' === $path) {
                $script = BridgeScript::source();
                $etag = '"' . substr(hash('sha256', $script), 0, 16) . '"';

                return Response::text('HEAD' === $method ? '' : $script, 200, [
                    'Content-Type' => 'text/javascript; charset=utf-8',
                    'ETag' => $etag,
                    'Cache-Control' => 'public, max-age=300',
                    'X-Content-Type-Options' => 'nosniff',
                ]);
            }
        }

        // Normalize and sanitize Kibanno native shell client hints (fail closed to `web`)
        $platform = strtolower(trim($request->getHeaderLine('X-Kibanno-Platform')));
        $platform = in_array($platform, self::ALLOWED_PLATFORMS, true) ? $platform : 'web';

        $formFactor = strtolower(trim($request->getHeaderLine('X-Kibanno-Form-Factor')));
        $formFactor = in_array($formFactor, self::ALLOWED_FORM_FACTORS, true) ? $formFactor : 'web';

        $chrome = strtolower(trim($request->getHeaderLine('X-Kibanno-Chrome')));
        $chrome = in_array($chrome, self::ALLOWED_CHROME, true) ? $chrome : ('web' === $platform ? 'web' : 'native');

        $isNative = 'web' !== $platform;

        $enriched = $request
            ->withAttribute('kibanno.native', $isNative)
            ->withAttribute('kibanno.platform', $platform)
            ->withAttribute('kibanno.form_factor', $formFactor)
            ->withAttribute('kibanno.chrome', $chrome);

        $response = $handler->handle($enriched);

        // Ensure Vary includes X-Kibanno-Chrome so CDNs/caches never mix native & web chrome HTML
        $existingVary = $response->getHeaderLine('Vary');
        if (!str_contains(strtolower($existingVary), 'x-kibanno-chrome')) {
            $vary = '' === $existingVary ? 'X-Kibanno-Chrome' : $existingVary . ', X-Kibanno-Chrome';
            $response = $response->withHeader('Vary', $vary);
        }

        return $response;
    }
}
