/* Kibanno.com — Strict-CSP Interactive Controller (Zero Inline JS, Zero eval) */
(() => {
  "use strict";

  const ALLOWED_THEMES = new Set(["sumi", "washi", "indigo", "matcha", "kintsugi"]);
  const ALLOWED_RADII = new Set(["sharp", "default", "rounded"]);
  const root = document.documentElement;
  const copyTimers = new WeakMap();

  const safeGet = (k) => {
    try {
      return window.localStorage.getItem(k);
    } catch (_e) {
      return null;
    }
  };

  const safeSet = (k, v) => {
    try {
      window.localStorage.setItem(k, v);
    } catch (_e) {
      // Ignore blocked storage
    }
  };

  const applyTheme = (raw) => {
    const theme = ALLOWED_THEMES.has(raw) ? raw : "sumi";
    root.setAttribute("data-zokeibi-theme", theme);
    safeSet("kibanno-theme", theme);
    document.querySelectorAll("[data-set-theme]").forEach((btn) => {
      const active = btn.getAttribute("data-set-theme") === theme;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", active ? "true" : "false");
    });
  };

  const applyRadius = (raw) => {
    const radius = ALLOWED_RADII.has(raw) ? raw : "default";
    root.setAttribute("data-zokeibi-radius", radius);
    safeSet("kibanno-radius", radius);
    document.querySelectorAll("[data-set-radius]").forEach((btn) => {
      const active = btn.getAttribute("data-set-radius") === radius;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", active ? "true" : "false");
    });
  };

  applyTheme(safeGet("kibanno-theme") || "sumi");
  applyRadius(safeGet("kibanno-radius") || "default");

  // Interactive Adaptive Shell Simulator
  const simDevice = document.getElementById("kb-sim-device");
  const simPanes = document.getElementById("kb-sim-panes");
  const simTopTitle = document.getElementById("kb-sim-top-title");
  const simBackBtn = document.getElementById("kb-sim-back");
  const simDetailDomain = document.getElementById("kb-sim-detail-domain");
  const simDetailPrice = document.getElementById("kb-sim-detail-price");
  const simDetailMeta = document.getElementById("kb-sim-detail-meta");
  const simSheetBackdrop = document.getElementById("kb-sim-sheet-backdrop");
  const simSheetTitle = document.getElementById("kb-sim-sheet-title");
  const simSheetBody = document.getElementById("kb-sim-sheet-body");
  const simLog = document.getElementById("kb-sim-log");
  const simHeaderHint = document.getElementById("kb-sim-header-hint");

  const simLots = {
    "42": { domain: "kibanno.dev", price: 4300, bids: 28, code: "kbn42", note: "Popcorn Bidding · 2m 45s left" },
    "43": { domain: "kongono.io", price: 6150, bids: 41, code: "kgn43", note: "Reserve Met · 14m left" },
    "44": { domain: "zokeibi.ai", price: 3850, bids: 19, code: "zkb44", note: "No Reserve · 42m left" }
  };

  const simState = {
    device: "phone",
    tab: "auctions",
    lotId: "42",
    detailOpen: false
  };

  const logEvent = (line) => {
    if (!simLog) return;
    const now = new Date().toTimeString().slice(0, 8);
    const prev = simLog.textContent ? simLog.textContent.split("\n").slice(-7) : [];
    prev.push("[" + now + "] " + line);
    simLog.textContent = prev.join("\n");
    simLog.scrollTop = simLog.scrollHeight;
  };

  const renderSim = () => {
    if (!simDevice || !simPanes) return;
    simDevice.setAttribute("data-sim-device", simState.device);

    const headersMap = {
      phone: "X-Kibanno-Platform: android · Form-Factor: phone · Chrome: native",
      tablet: "X-Kibanno-Platform: ios · Form-Factor: tablet · Chrome: native",
      desktop: "X-Kibanno-Platform: windows · Form-Factor: desktop · Sidecar: 127.0.0.1"
    };
    if (simHeaderHint) simHeaderHint.textContent = headersMap[simState.device];

    document.querySelectorAll("[data-sim-mode]").forEach((b) => {
      const active = b.getAttribute("data-sim-mode") === simState.device;
      b.classList.toggle("is-active", active);
      b.setAttribute("aria-pressed", active ? "true" : "false");
    });

    document.querySelectorAll("[data-sim-tab]").forEach((b) => {
      const active = b.getAttribute("data-sim-tab") === simState.tab;
      b.classList.toggle("is-active", active);
    });

    const showSplitOrPush = simState.device !== "phone" || simState.detailOpen;
    simPanes.classList.toggle("has-detail", showSplitOrPush);
    const detailPane = document.getElementById("kb-sim-detail");
    if (detailPane) {
      detailPane.hidden = !showSplitOrPush;
    }

    if (simBackBtn) {
      simBackBtn.hidden = !(simState.device === "phone" && simState.detailOpen);
    }

    const lot = simLots[simState.lotId] || simLots["42"];
    if (simTopTitle) {
      if (simState.device === "phone" && simState.detailOpen) {
        simTopTitle.textContent = lot.domain;
      } else {
        const labels = { auctions: "BidByLink — Auctions", watchlist: "Watchlist", activity: "Live Activity", account: "Device & Vault Lab" };
        simTopTitle.textContent = labels[simState.tab] || "BidByLink";
      }
    }

    if (simDetailDomain) simDetailDomain.textContent = lot.domain;
    if (simDetailPrice) simDetailPrice.textContent = "$" + lot.price.toLocaleString("en-US");
    if (simDetailMeta) simDetailMeta.textContent = lot.bids + " bids · bbl.to/" + lot.code + " · " + lot.note;

    document.querySelectorAll("[data-sim-lot]").forEach((btn) => {
      const id = btn.getAttribute("data-sim-lot") || "";
      btn.classList.toggle("is-selected", id === simState.lotId);
      const priceEl = btn.querySelector(".kb-sim-price");
      if (priceEl && simLots[id]) {
        priceEl.textContent = "$" + simLots[id].price.toLocaleString("en-US");
      }
    });
  };

  const openSimSheet = (title, body) => {
    if (!simSheetBackdrop || !simSheetTitle || !simSheetBody) return;
    simSheetTitle.textContent = title;
    simSheetBody.textContent = body;
    simSheetBackdrop.hidden = false;
  };

  if (simDevice) {
    renderSim();
  }

  document.addEventListener("click", (event) => {
    const target = event.target;
    if (!(target instanceof Element)) return;

    const themeBtn = target.closest("[data-set-theme]");
    if (themeBtn) {
      applyTheme(themeBtn.getAttribute("data-set-theme") || "sumi");
      return;
    }

    const radiusBtn = target.closest("[data-set-radius]");
    if (radiusBtn) {
      applyRadius(radiusBtn.getAttribute("data-set-radius") || "default");
      return;
    }

    const modeBtn = target.closest("[data-sim-mode]");
    if (modeBtn) {
      simState.device = modeBtn.getAttribute("data-sim-mode") || "phone";
      simState.detailOpen = simState.device !== "phone";
      renderSim();
      logEvent("Shell switched -> " + simState.device.toUpperCase() + " (Vault: 4 SHA-384 assets · 0 ms)");
      return;
    }

    const tabBtn = target.closest("[data-sim-tab]");
    if (tabBtn) {
      simState.tab = tabBtn.getAttribute("data-sim-tab") || "auctions";
      if (simState.device === "phone") simState.detailOpen = false;
      renderSim();
      logEvent("Native tab -> /" + (simState.tab === "auctions" ? "" : simState.tab));
      return;
    }

    const lotBtn = target.closest("[data-sim-lot]");
    if (lotBtn) {
      simState.lotId = lotBtn.getAttribute("data-sim-lot") || "42";
      simState.detailOpen = true;
      renderSim();
      const pres = simState.device === "phone" ? "push (native back stack)" : "detail (split pane)";
      logEvent("Route /lots/" + simState.lotId + " -> Presentation::" + pres);
      return;
    }

    if (target.closest("#kb-sim-back")) {
      simState.detailOpen = false;
      renderSim();
      logEvent("BackHandler -> popped native stack to /");
      return;
    }

    const quickBidBtn = target.closest("[data-sim-quick-bid]");
    if (quickBidBtn) {
      const lot = simLots[simState.lotId];
      if (lot) {
        lot.price += 50;
        lot.bids += 1;
        renderSim();
        logEvent("bridge.call('haptics','medium') -> OK · POST /api/lots/" + simState.lotId + "/bid ($" + lot.price + ")");
      }
      return;
    }

    if (target.closest("[data-sim-open-sheet]")) {
      const lot = simLots[simState.lotId];
      const pres = simState.device === "phone" ? "Native ModalBottomSheet" : "Native Modal Dialog";
      openSimSheet(
        pres + " — Bid on " + lot.domain,
        "Route /lots/" + simState.lotId + "/bid intercepted by RouteResolver. On submit, page calls bridge.call('navigation','dismiss') to close the sheet and refresh the lot."
      );
      logEvent("Route /lots/" + simState.lotId + "/bid -> " + pres);
      return;
    }

    if (target.closest("[data-sim-open-qr]")) {
      openSimSheet(
        "Native Escape Hatch — QrLoginScanner",
        "Route /scan-login matched #[NativeScreen('QrLoginScanner')]. WebView is hidden and pure Jetpack Compose / SwiftUI mounts directly from NativeScreenRegistry."
      );
      logEvent("Route /scan-login -> NativeScreenRegistry('QrLoginScanner')");
      return;
    }

    if (target.closest("[data-sim-close-sheet]") || target === simSheetBackdrop) {
      if (simSheetBackdrop) simSheetBackdrop.hidden = true;
      logEvent("bridge.call('navigation','dismiss') -> modal closed & parent refreshed");
      return;
    }

    const bridgeBtn = target.closest("[data-sim-bridge]");
    if (bridgeBtn) {
      const kind = bridgeBtn.getAttribute("data-sim-bridge") || "";
      const messages = {
        biometrics: "BridgeGuard[nonce=OK, origin=PINNED, acl=biometrics] -> Face/Touch ID verified",
        keychain: "BridgeGuard[acl=keychain] -> AES-256-GCM Hardware Keystore round-trip OK",
        external: "OriginPolicy[https://evil.invalid] -> DENIED bridge, opened isolated Custom Tab",
        vault: "AssetVault[/assets/zokeibi.min.css] -> SHA-384 verified · 75.4 KB served in 0 ms"
      };
      logEvent(messages[kind] || "Bridge call verified");
      return;
    }

    const codeTab = target.closest("[data-code-tab]");
    if (codeTab) {
      const tabId = codeTab.getAttribute("data-code-tab") || "";
      document.querySelectorAll("[data-code-tab]").forEach((b) => {
        const active = b.getAttribute("data-code-tab") === tabId;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      document.querySelectorAll("[data-code-panel]").forEach((panel) => {
        panel.hidden = panel.getAttribute("data-code-panel") !== tabId;
      });
      return;
    }

    const copyBtn = target.closest("[data-copy-cmd], [data-copy-active-code]");
    if (copyBtn) {
      let text = copyBtn.getAttribute("data-copy-cmd") || "";
      if (copyBtn.hasAttribute("data-copy-active-code")) {
        const visiblePanel = document.querySelector("[data-code-panel]:not([hidden])");
        text = visiblePanel ? (visiblePanel.textContent || "").trim() : "";
      }
      if (!copyBtn.dataset.origLabel) copyBtn.dataset.origLabel = copyBtn.textContent || "Copy";
      const finish = (label) => {
        const prev = copyTimers.get(copyBtn);
        if (prev) window.clearTimeout(prev);
        copyBtn.textContent = label;
        const timer = window.setTimeout(() => {
          copyBtn.textContent = copyBtn.dataset.origLabel || "Copy";
          copyTimers.delete(copyBtn);
        }, 1600);
        copyTimers.set(copyBtn, timer);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard
          .writeText(text)
          .then(() => finish("Copied!"))
          .catch(() => finish("Copy failed"));
      } else {
        finish("Copy unavailable");
      }
    }
  });
})();
