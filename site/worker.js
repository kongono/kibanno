const SECURITY_HEADERS = {
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains; preload",
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Cross-Origin-Opener-Policy": "same-origin",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Permissions-Policy": "camera=(), microphone=(), geolocation=()",
  "Content-Security-Policy":
    "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'; upgrade-insecure-requests",
};

function withSecurityHeaders(resp, extraHeaders = {}) {
  const headers = new Headers(resp.headers);
  for (const [k, v] of Object.entries(SECURITY_HEADERS)) {
    headers.set(k, v);
  }
  for (const [k, v] of Object.entries(extraHeaders)) {
    headers.set(k, v);
  }
  return new Response(resp.body, {
    status: resp.status,
    statusText: resp.statusText,
    headers,
  });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (url.hostname === "www.kibanno.com") {
      url.hostname = "kibanno.com";
      return Response.redirect(url.toString(), 301);
    }

    const resp = await env.ASSETS.fetch(request);
    const extra = {};
    if (url.pathname.startsWith("/dist/")) {
      extra["Access-Control-Allow-Origin"] = "*";
      extra["Cross-Origin-Resource-Policy"] = "cross-origin";
      if (url.pathname === "/dist/manifest.json") {
        extra["Content-Type"] = "application/json; charset=utf-8";
        extra["Cache-Control"] = "public, max-age=3600";
      } else if (url.pathname.startsWith("/dist/v1.0.0/")) {
        extra["Content-Type"] = "text/javascript; charset=utf-8";
        extra["Cache-Control"] = "public, max-age=31536000, immutable";
      } else {
        extra["Content-Type"] = "text/javascript; charset=utf-8";
        extra["Cache-Control"] = "public, max-age=86400, stale-while-revalidate=604800";
      }
    } else if (url.pathname.startsWith("/assets/")) {
      extra["Cache-Control"] = "public, max-age=3600, stale-while-revalidate=86400";
    } else if (url.pathname === "/llms.txt" || url.pathname === "/robots.txt" || url.pathname === "/install.sh" || url.pathname === "/install.ps1") {
      extra["Content-Type"] = "text/plain; charset=utf-8";
      extra["Cache-Control"] = "public, max-age=300";
    } else if (url.pathname === "/sitemap.xml") {
      extra["Content-Type"] = "application/xml; charset=utf-8";
      extra["Cache-Control"] = "public, max-age=3600";
    } else {
      extra["Cache-Control"] = "public, max-age=300, stale-while-revalidate=3600";
    }

    return withSecurityHeaders(resp, extra);
  },
};
