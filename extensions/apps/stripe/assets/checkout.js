// Responsibility: the Stripe Payment Element inside the shop's provider frame; confirmation runs on the server, messages to the shop only ask it to reconcile.
(function () {
  "use strict";
  var root = document.getElementById("veyndo-stripe");
  var parent = root.dataset.parent || "";
  var standalone = root.dataset.standalone === "true";
  var token = root.dataset.session || "";
  var base = root.dataset.base || "";
  var nonce = "";
  var config = null;
  var stripe = null;
  var elements = null;
  var busy = false;
  var button = document.getElementById("pay");
  var status = document.getElementById("status");

  function post(message) {
    if (standalone || !parent) return;
    message.nonce = nonce;
    window.parent.postMessage(message, parent);
  }
  function show(text, alert) {
    status.textContent = text || "";
    status.setAttribute("role", alert ? "alert" : "status");
  }
  function call(path, body) {
    return fetch(base + "/" + path, {
      method: "POST",
      credentials: "omit",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    }).then(function (r) {
      return r.json().then(function (v) {
        if (!r.ok) throw new Error(v.error || "error");
        return v;
      });
    });
  }
  function finished() {
    show(root.dataset.textDone, false);
    button.hidden = true;
    post({ type: "veyndo.payment.changed" });
    if (standalone && config && config.returnUrl) window.location.assign(config.returnUrl);
  }
  function redirect() {
    show(root.dataset.textRedirect, false);
    if (standalone) {
      window.location.assign(config.approvalUrl);
      return;
    }
    post({ type: "veyndo.payment.changed" });
    // The shop navigates only to the approval link it already received from the server.
    var tries = 0;
    var timer = window.setInterval(function () {
      post({ type: "veyndo.payment.redirect", url: config.approvalUrl });
      if (++tries > 40) window.clearInterval(timer);
    }, 500);
  }
  function confirm(confirmationToken) {
    return call("confirm", { sessionToken: token, confirmationToken: confirmationToken }).then(function (r) {
      if (r.next === "sdk") {
        return stripe.handleNextAction({ clientSecret: r.clientSecret }).then(function (result) {
          if (result.error) throw new Error(root.dataset.textDeclined);
          finished();
        });
      }
      if (r.next === "redirect") return redirect();
      if (r.next === "retry") throw new Error(root.dataset.textDeclined);
      finished();
    });
  }
  function pay() {
    if (busy || !elements) return;
    busy = true;
    button.disabled = true;
    show(root.dataset.textProcessing, false);
    elements
      .submit()
      .then(function (submitted) {
        if (submitted.error) throw new Error(submitted.error.message);
        return stripe.createConfirmationToken({ elements: elements, params: { return_url: config.returnUrl } });
      })
      .then(function (created) {
        if (created.error) throw new Error(created.error.message);
        return confirm(created.confirmationToken.id);
      })
      .catch(function (e) {
        show(e && e.message ? e.message : root.dataset.textError, true);
      })
      .then(function () {
        busy = false;
        button.disabled = false;
      });
  }
  function start() {
    call("session", { sessionToken: token })
      .then(function (c) {
        config = c;
        if (c.action === "sdk") {
          stripe = window.Stripe(c.publishableKey, { stripeAccount: c.stripeAccount, locale: c.locale });
          post({ type: "veyndo.payment.ready" });
          show(root.dataset.textProcessing, false);
          stripe.handleNextAction({ clientSecret: c.clientSecret }).then(function (result) {
            if (result.error) show(root.dataset.textDeclined, true);
            else finished();
          });
          return;
        }
        if (c.complete) {
          post({ type: "veyndo.payment.ready" });
          finished();
          return;
        }
        stripe = window.Stripe(c.publishableKey, { stripeAccount: c.stripeAccount, locale: c.locale });
        var options = { mode: "payment", amount: c.amount, currency: c.currency, captureMethod: c.captureMethod };
        if (c.setupFutureUsage) options.setupFutureUsage = c.setupFutureUsage;
        if (c.paymentMethodTypes) options.paymentMethodTypes = c.paymentMethodTypes;
        elements = stripe.elements(options);
        var element = elements.create("payment", { layout: "tabs" });
        element.on("ready", function () {
          button.hidden = false;
          show("", false);
          post({ type: "veyndo.payment.ready" });
        });
        element.on("loaderror", function () {
          show(root.dataset.textError, true);
        });
        element.mount("#element");
      })
      .catch(function () {
        show(root.dataset.textError, true);
      });
  }
  button.addEventListener("click", pay);
  if (standalone) {
    start();
    return;
  }
  window.addEventListener("message", function (event) {
    if (event.origin !== parent || event.source !== window.parent) return;
    var data = event.data || {};
    if (data.type !== "veyndo.payment.init" || token) return;
    if (typeof data.sessionToken !== "string" || typeof data.nonce !== "string") return;
    token = data.sessionToken;
    nonce = data.nonce;
    start();
  });
})();
