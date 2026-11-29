<?php

declare(strict_types=1);

namespace Kongono\Kibanno;

/**
 * Zero-npm, strict-CSP (<4 KB) Kibanno Protocol v1 client bridge runtime.
 *
 * Served externally at `/_kibanno/bridge.js` (zero inline scripts, zero eval).
 * Automatically adapts to Tauri v2 Desktop, Swift WKWebView, Kotlin WebView, or plain Web fallback.
 */
final class BridgeScript
{
    public static function source(): string
    {
        return <<<'JS'
(function () {
  "use strict";
  if (window.Kibanno && window.Kibanno.__v === 1) return;

  const env = window.__KIBANNO_ENV__ || {
    platform: "web",
    formFactor: "web",
    chrome: "web",
    nonce: "",
    capabilities: []
  };

  const root = document.documentElement;
  root.dataset.kibannoPlatform = env.platform || "web";
  root.dataset.kibannoFormFactor = env.formFactor || "web";
  root.dataset.kibannoChrome = env.chrome || "web";

  const pending = new Map();
  let seq = 0;

  function resolveResponse(resp) {
    if (!resp || typeof resp !== "object" || !resp.id) return;
    const entry = pending.get(resp.id);
    if (!entry) return;
    pending.delete(resp.id);
    if (resp.ok) entry.resolve(resp.data);
    else entry.reject(Object.assign(new Error((resp.error && resp.error.message) || "Bridge error"), {
      code: (resp.error && resp.error.code) || "INTERNAL_ERROR"
    }));
  }

  function dispatchNativeEvent(evt) {
    if (!evt || typeof evt.event !== "string") return;
    window.dispatchEvent(new CustomEvent(evt.event, { detail: evt.data || {} }));
  }

  function postToHost(envelope) {
    // 1. Tauri v2 Desktop IPC
    if (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === "function") {
      return window.__TAURI_INTERNALS__.invoke("kibanno_bridge", { request: envelope });
    }
    // 2. Apple Swift WKWebView MessageHandler
    if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.kibanno) {
      return new Promise(function (resolve, reject) {
        pending.set(envelope.id, { resolve, reject });
        window.webkit.messageHandlers.kibanno.postMessage(envelope);
      });
    }
    // 3. Android Kotlin WebView JavascriptInterface
    if (window.__KIBANNO_ANDROID__ && typeof window.__KIBANNO_ANDROID__.postMessage === "function") {
      return new Promise(function (resolve, reject) {
        pending.set(envelope.id, { resolve, reject });
        window.__KIBANNO_ANDROID__.postMessage(JSON.stringify(envelope));
      });
    }
    return Promise.resolve({
      v: 1,
      id: envelope.id,
      ok: false,
      error: { code: "UNAVAILABLE", message: "Not running inside a Kibanno native shell" }
    });
  }

  async function call(capability, action, payload) {
    const id = "kbn_" + (++seq) + "_" + Date.now().toString(36);
    const envelope = {
      v: 1,
      id: id,
      nonce: env.nonce || "",
      capability: capability,
      action: action,
      payload: payload && typeof payload === "object" ? payload : {}
    };
    const resp = await postToHost(envelope);
    if (resp && typeof resp === "object" && "ok" in resp) {
      if (resp.ok) return resp.data;
      throw Object.assign(new Error((resp.error && resp.error.message) || "Bridge error"), {
        code: (resp.error && resp.error.code) || "INTERNAL_ERROR"
      });
    }
    return resp;
  }

  // Declarative HTML / Live 2.5 bindings (strict-CSP safe, no inline onclick needed)
  document.addEventListener("click", function (ev) {
    const target = ev.target instanceof Element ? ev.target.closest("[data-kbn-haptic],[data-kbn-share],[data-kbn-notify],[data-kbn-nav]") : null;
    if (!target) return;

    const haptic = target.getAttribute("data-kbn-haptic");
    if (haptic) {
      call("haptics", "impact", { style: haptic }).catch(function () {});
    }

    const shareUrl = target.getAttribute("data-kbn-share");
    if (shareUrl) {
      ev.preventDefault();
      call("share", "open", {
        url: shareUrl,
        title: target.getAttribute("data-kbn-share-title") || document.title
      }).catch(function () {
        if (navigator.share) navigator.share({ url: shareUrl, title: document.title }).catch(function () {});
      });
    }

    const notifyBody = target.getAttribute("data-kbn-notify");
    if (notifyBody) {
      call("desktop.notifications", "notify", {
        title: target.getAttribute("data-kbn-notify-title") || document.title,
        body: notifyBody
      }).catch(function () {});
    }

    const navAction = target.getAttribute("data-kbn-nav");
    if (navAction) {
      ev.preventDefault();
      const href = target.getAttribute("href") || target.getAttribute("data-kbn-url") || "";
      call("navigation", navAction, { url: href }).catch(function () {
        if (href) window.location.assign(href);
      });
    }
  });

  window.Kibanno = Object.freeze({
    __v: 1,
    platform: env.platform || "web",
    formFactor: env.formFactor || "web",
    chrome: env.chrome || "web",
    isNative: (env.platform || "web") !== "web",
    capabilities: Object.freeze(Array.isArray(env.capabilities) ? env.capabilities.slice() : []),
    call: call,
    haptic: function (style) { return call("haptics", "impact", { style: style || "light" }); },
    share: function (url, title) { return call("share", "open", { url: url, title: title || document.title }); },
    clipboardWrite: function (text) { return call("clipboard", "write", { text: String(text || "") }); },
    clipboardRead: function () { return call("clipboard", "read", {}); },
    pushRequestPermission: function () { return call("push", "request_permission", {}); },
    pushGetToken: function () { return call("push", "get_token", {}); },
    pushSetBadge: function (count) { return call("push", "set_badge", { count: Number(count || 0) }); },
    notify: function (title, body) { return call("desktop.notifications", "notify", { title: title, body: body }); },
    deviceInfo: function () { return call("device", "info", {}); },
    keychainGet: function (key) { return call("keychain", "get", { key: key }); },
    keychainSet: function (key, value) { return call("keychain", "set", { key: key, value: value }); },
    keychainDelete: function (key) { return call("keychain", "delete", { key: key }); },
    __receive: resolveResponse,
    __event: dispatchNativeEvent
  });

  window.dispatchEvent(new CustomEvent("kibanno:ready", {
    detail: {
      platform: window.Kibanno.platform,
      formFactor: window.Kibanno.formFactor,
      chrome: window.Kibanno.chrome,
      isNative: window.Kibanno.isNative
    }
  }));
})();
JS;
    }
}
