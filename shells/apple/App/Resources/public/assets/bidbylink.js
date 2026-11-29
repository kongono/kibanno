(function () {
  "use strict";

  const toastEl = document.getElementById("bbl-toast");
  let toastTimer = null;

  function kibannoEnv() {
    const env = window.__KIBANNO_ENV__;
    const ds = document.documentElement ? document.documentElement.dataset : {};
    return {
      platform: (env && env.platform) || ds.kibannoPlatform || "web",
      formFactor: (env && env.formFactor) || ds.kibannoFormFactor || "web",
      chrome: (env && env.chrome) || ds.kibannoChrome || "web"
    };
  }

  function kibannoHeaders(extra) {
    const env = kibannoEnv();
    return Object.assign(
      {
        "Accept": "application/json",
        "X-Kibanno-Platform": env.platform,
        "X-Kibanno-Form-Factor": env.formFactor,
        "X-Kibanno-Chrome": env.chrome
      },
      extra || {}
    );
  }

  function syncRuntimeBadges() {
    const env = kibannoEnv();
    const pNames = { ios: "iOS", android: "Android", windows: "Windows", macos: "macOS", linux: "Linux", web: "Web" };
    const pLabel = pNames[env.platform] || env.platform;
    const ffLabel = env.formFactor ? env.formFactor.charAt(0).toUpperCase() + env.formFactor.slice(1) : "Web";
    const devBadge = document.getElementById("bbl-device-badge");
    if (devBadge) {
      devBadge.textContent = env.platform === "web" ? "Live Sync · Web" : "Live Sync · " + pLabel + " · " + ffLabel;
    }
    const envBadge = document.getElementById("bbl-env-badge");
    if (envBadge) {
      envBadge.textContent = "Runtime hints: " + env.platform + " · " + env.formFactor + " · chrome=" + env.chrome;
    }
  }
  syncRuntimeBadges();

  function escapeHtml(str) {
    return String(str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function showToast(msg) {
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () {
      toastEl.hidden = true;
    }, 2800);
  }

  function formatUsd(n) {
    return "$" + Number(n).toLocaleString("en-US");
  }

  function flashEl(el) {
    if (!el) return;
    el.classList.remove("bbl-flash");
    void el.offsetWidth;
    el.classList.add("bbl-flash");
  }

  function applyLotUpdate(id, lot) {
    const priceFmt = formatUsd(lot.current_bid);
    const nextBid = Number(lot.current_bid) + 50;

    const cardPrice = document.getElementById("card-price-" + id);
    if (cardPrice && cardPrice.textContent !== priceFmt) {
      cardPrice.textContent = priceFmt;
      flashEl(cardPrice);
    }
    const cardBids = document.getElementById("card-bids-" + id);
    if (cardBids) cardBids.textContent = String(lot.bid_count);
    const cardLeader = document.getElementById("card-leader-" + id);
    if (cardLeader) cardLeader.textContent = String(lot.leader);

    const card = document.querySelector('[data-bbl-lot-card="' + id + '"]');
    if (card) {
      const qb = card.querySelector("[data-bbl-quick-bid]");
      if (qb) {
        qb.setAttribute("data-amount", String(nextBid));
        qb.textContent = "Quick Bid " + formatUsd(nextBid);
      }
      const cd = document.getElementById("card-cd-" + id);
      if (cd && lot.ends_iso && cd.getAttribute("data-z-countdown") !== lot.ends_iso) {
        cd.setAttribute("data-z-countdown", lot.ends_iso);
        window.dispatchEvent(new CustomEvent("kongono:sse-patch", { detail: { target: "#card-cd-" + id } }));
      }
    }

    const lotPrice = document.getElementById("lot-price-" + id);
    if (lotPrice && lotPrice.textContent !== priceFmt) {
      lotPrice.textContent = priceFmt;
      flashEl(lotPrice);
    }
    const lotBids = document.getElementById("lot-bids-" + id);
    if (lotBids) lotBids.textContent = String(lot.bid_count);
    const lotLeader = document.getElementById("lot-leader-" + id);
    if (lotLeader) lotLeader.textContent = String(lot.leader);

    const detail = document.querySelector('[data-bbl-lot-detail="' + id + '"]');
    if (detail) {
      const buttons = detail.querySelectorAll("[data-bbl-quick-bid]");
      const bumps = [50, 100, 250];
      buttons.forEach(function (btn, idx) {
        const bump = bumps[idx] || 50;
        const amt = Number(lot.current_bid) + bump;
        btn.setAttribute("data-amount", String(amt));
        btn.textContent = "Bid " + formatUsd(amt) + " (+$" + bump + ")";
      });
      const lcd = document.getElementById("lot-cd-" + id);
      if (lcd && lot.ends_iso && lcd.getAttribute("data-z-countdown") !== lot.ends_iso) {
        lcd.setAttribute("data-z-countdown", lot.ends_iso);
        window.dispatchEvent(new CustomEvent("kongono:sse-patch", { detail: { target: "#lot-cd-" + id } }));
      }
      const hist = document.getElementById("bbl-lot-history");
      if (hist && Array.isArray(lot.bids)) {
        hist.innerHTML = lot.bids
          .map(function (b) {
            const pop = b.popcorn ? ' <span class="z-badge z-badge-amber">+5m Popcorn</span>' : "";
            return (
              '<div class="bbl-bid-row"><div><strong>' +
              escapeHtml(b.bidder || "") +
              '</strong> <span class="z-badge">' +
              escapeHtml(b.device || "Web") +
              "</span>" +
              pop +
              '</div><strong class="z-tabular">' +
              formatUsd(b.amount || 0) +
              "</strong></div>"
            );
          })
          .join("");
      }
    }
  }

  // Quick-bid + Watchlist + Native Bridge Workbench handlers
  document.addEventListener("click", async function (ev) {
    const target = ev.target instanceof Element ? ev.target.closest("[data-bbl-quick-bid],[data-bbl-watch],[data-bbl-bridge]") : null;
    if (!target) return;

    const bidLotId = target.getAttribute("data-bbl-quick-bid");
    if (bidLotId) {
      ev.preventDefault();
      const amount = Number(target.getAttribute("data-amount") || "0");
      try {
        const resp = await fetch("/api/lots/" + bidLotId + "/bid", {
          method: "POST",
          headers: kibannoHeaders({ "Content-Type": "application/json" }),
          body: JSON.stringify({ amount: amount, bidder: "anthony.dev" })
        });
        const data = await resp.json();
        if (data.ok && data.lot) {
          applyLotUpdate(bidLotId, data.lot);
          const msg = data.popcorn_extended
            ? "Bid " + formatUsd(amount) + " placed! Popcorn bidding +5m!"
            : "Bid " + formatUsd(amount) + " placed on " + data.lot.domain;
          showToast(msg);
          const fb = document.getElementById("bbl-bid-feedback");
          if (fb) fb.textContent = msg;
          if (window.Kibanno && window.Kibanno.isNative) {
            window.Kibanno.notify("Bid Confirmed", msg).catch(function () {});
          }
          pollSync();
        } else {
          showToast(data.error || "Bid rejected");
        }
      } catch (e) {
        showToast("Network error placing bid");
      }
      return;
    }

    const watchLotId = target.getAttribute("data-bbl-watch");
    if (watchLotId) {
      ev.preventDefault();
      try {
        const resp = await fetch("/api/lots/" + watchLotId + "/watch", {
          method: "POST",
          headers: kibannoHeaders()
        });
        const data = await resp.json();
        if (target.classList.contains("bbl-star")) {
          target.classList.toggle("is-watched", !!data.watched);
          target.textContent = data.watched ? "★" : "☆";
        } else {
          target.textContent = data.watched ? "★ Watching" : "☆ Watch";
        }
        const kw = document.getElementById("kpi-watch");
        if (kw && typeof data.count === "number") kw.textContent = String(data.count);
        showToast(data.watched ? "Added to Watchlist" : "Removed from Watchlist");
      } catch (e) {
        showToast("Could not update watchlist");
      }
      return;
    }

    const bridgeAction = target.getAttribute("data-bbl-bridge");
    if (bridgeAction) {
      const out = document.getElementById("bbl-bridge-out");
      function print(val) {
        if (out) out.textContent = JSON.stringify(val, null, 2);
      }
      if (!window.Kibanno) {
        print({ error: "BRIDGE_MISSING" });
        return;
      }
      try {
        if (bridgeAction === "device") {
          print(await window.Kibanno.deviceInfo());
        } else if (bridgeAction === "biometrics") {
          const avail = await window.Kibanno.call("biometrics", "is_available", {});
          if (avail && avail.available) {
            print(await window.Kibanno.call("biometrics", "verify", { reason: "Confirm BidByLink vault access" }));
          } else {
            print({ biometrics: avail });
          }
        } else if (bridgeAction === "keychain") {
          await window.Kibanno.keychainSet("bidbylink_session", "kbn_secret_" + Date.now());
          const got = await window.Kibanno.keychainGet("bidbylink_session");
          await window.Kibanno.keychainDelete("bidbylink_session");
          print({ hardware_vault: "AES-256-GCM / OS Keychain", roundtrip_ok: !!(got && got.found) });
        } else if (bridgeAction === "haptic") {
          print(await window.Kibanno.haptic("heavy"));
        } else if (bridgeAction === "clipboard") {
          await window.Kibanno.clipboardWrite("https://bbl.to/kbn42");
          const readBack = await window.Kibanno.clipboardRead();
          print({ clipboard_roundtrip: true, text: readBack && readBack.text });
        } else if (bridgeAction === "push") {
          const perm = await window.Kibanno.pushRequestPermission();
          const tok = await window.Kibanno.pushGetToken();
          print({ permission: perm, registration: tok });
        }
      } catch (err) {
        print({ code: err.code || "ERROR", message: err.message });
      }
    }
  });

  // Native bottom-sheet custom bid submission -> dismiss native sheet on success!
  const sheetForm = document.querySelector("[data-bbl-sheet-form]");
  if (sheetForm) {
    sheetForm.addEventListener("submit", async function (ev) {
      ev.preventDefault();
      const lotId = sheetForm.getAttribute("data-bbl-sheet-form");
      const amount = Number(document.getElementById("bid-amount").value || "0");
      const bidder = String(document.getElementById("bid-handle").value || "anthony.dev");
      const fb = document.getElementById("bbl-sheet-feedback");
      try {
        const resp = await fetch("/api/lots/" + lotId + "/bid", {
          method: "POST",
          headers: kibannoHeaders({ "Content-Type": "application/json" }),
          body: JSON.stringify({ amount: amount, bidder: bidder })
        });
        const data = await resp.json();
        if (data.ok) {
          if (fb) fb.textContent = "Bid confirmed!";
          if (window.Kibanno && window.Kibanno.isNative) {
            await window.Kibanno.haptic("heavy").catch(function () {});
            await window.Kibanno.call("navigation", "dismiss", {}).catch(function () {
              window.location.assign("/lots/" + lotId);
            });
          } else {
            window.location.assign("/lots/" + lotId);
          }
        } else if (fb) {
          fb.textContent = data.error || "Bid rejected";
        }
      } catch (e) {
        if (fb) fb.textContent = "Network error submitting bid";
      }
    });
  }

  // Real-time cross-device sync (keeps Phone, Tablet, and Desktop live without blocking php -S)
  async function pollSync() {
    if (document.hidden) return;
    try {
      const resp = await fetch("/api/live-sync", { headers: { "Accept": "application/json" } });
      if (!resp.ok) return;
      const snap = await resp.json();
      const kv = document.getElementById("kpi-volume");
      if (kv && typeof snap.total_volume === "number") kv.textContent = formatUsd(snap.total_volume);
      const kb = document.getElementById("kpi-bids");
      if (kb && typeof snap.total_bids === "number") kb.textContent = String(snap.total_bids);
      const kw = document.getElementById("kpi-watch");
      if (kw && typeof snap.watchlist_count === "number") kw.textContent = String(snap.watchlist_count);
      if (snap.lots && typeof snap.lots === "object") {
        Object.keys(snap.lots).forEach(function (id) {
          applyLotUpdate(id, snap.lots[id]);
        });
      }
      const actList = document.getElementById("bbl-activity-list");
      if (actList && Array.isArray(snap.activity)) {
        actList.innerHTML = snap.activity
          .map(function (item) {
            const pop = item.popcorn ? '<span class="z-badge z-badge-amber">Popcorn +5m</span>' : "";
            return (
              '<a class="bbl-activity-row" href="/lots/' +
              Number(item.lot_id || 0) +
              '" data-kbn-haptic="selection"><div class="bbl-activity-main"><div class="z-row"><strong>' +
              escapeHtml(item.domain || "") +
              '</strong><span class="z-badge">' +
              escapeHtml(item.device || "Web") +
              "</span>" +
              pop +
              '</div><span class="z-muted">' +
              escapeHtml(item.bidder || "") +
              ' placed a bid · <span class="z-mono">' +
              escapeHtml(item.at || "") +
              '</span></span></div><strong class="bbl-price z-tabular">' +
              formatUsd(item.amount || 0) +
              "</strong></a>"
            );
          })
          .join("");
      }
    } catch (_) {}
  }

  if (document.querySelector("[data-bbl-live-grid],[data-bbl-lot-detail],#bbl-activity-list")) {
    setInterval(pollSync, 2500);
  }
})();
