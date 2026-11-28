(function () {
  "use strict";
  const out = document.getElementById("bridge-out");
  function show(obj) {
    if (out) out.textContent = JSON.stringify(obj, null, 2);
  }

  window.addEventListener("kibanno:ready", function (ev) {
    show({ event: "kibanno:ready", detail: ev.detail });
  });

  const btnInfo = document.getElementById("btn-device-info");
  if (btnInfo) {
    btnInfo.addEventListener("click", async function () {
      try {
        show(await window.Kibanno.deviceInfo());
      } catch (err) {
        show({ error: err.code || "ERR", message: err.message });
      }
    });
  }

  const btnKeychain = document.getElementById("btn-keychain");
  if (btnKeychain) {
    btnKeychain.addEventListener("click", async function () {
      try {
        await window.Kibanno.keychainSet("demo_token", "kbn_verified_secret");
        const readBack = await window.Kibanno.keychainGet("demo_token");
        await window.Kibanno.keychainDelete("demo_token");
        show({ keychain_roundtrip: true, found: readBack && readBack.found });
      } catch (err) {
        show({ error: err.code || "ERR", message: err.message });
      }
    });
  }
})();
