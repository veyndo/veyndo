/* Standalone @veyndo/headless iframe runtime driving KPI counters, typed forms, receipt summaries, and Studio edit proposals. */
(function () {
  var actionsEl = document.getElementById("vy-actions");
  var INITIAL_ACTIONS = [];
  if (actionsEl && actionsEl.textContent) {
    try {
      INITIAL_ACTIONS = JSON.parse(actionsEl.textContent);
    } catch (_) {
      INITIAL_ACTIONS = [];
    }
  }
  var pendingCalls = {};
  var lastQuoteId = null;

  function setStatus(kind, label) {
    var dot = document.getElementById("status-dot");
    var lbl = document.getElementById("status-label");
    var badge = document.getElementById("receipt-badge");
    if (dot) dot.className = "vy-dot " + (kind || "");
    if (lbl) lbl.textContent = label;
    if (badge) badge.textContent = label;
  }

  function callHost(verb, actionId, args) {
    var reqId = "req-" + Math.random().toString(36).slice(2);
    var outgoing = Object.assign({}, args || {});
    if (
      verb === "commit_agreement" &&
      (!outgoing.quoteId || outgoing.quoteId === "") &&
      lastQuoteId
    ) {
      outgoing.quoteId = lastQuoteId;
    }
    setStatus("", "Running");
    return new Promise(function (resolve, reject) {
      pendingCalls[reqId] = { resolve: resolve, reject: reject };
      window.parent.postMessage(
        {
          type: "veyndo.headless.exec",
          requestId: reqId,
          verb: verb,
          actionId: actionId,
          args: outgoing,
        },
        "*",
      );
    });
  }

  function addKv(box, key, value) {
    var row = document.createElement("div");
    row.className = "vy-kv";
    var sk = document.createElement("span");
    sk.textContent = key;
    var sv = document.createElement("strong");
    sv.textContent = value;
    row.appendChild(sk);
    row.appendChild(sv);
    box.appendChild(row);
  }

  function renderReceiptSummary(rcpt) {
    var box = document.getElementById("receipt-summary");
    if (!box) return;
    box.innerHTML = "";
    if (!rcpt || typeof rcpt !== "object") return;
    var r = rcpt.result || rcpt;
    if (r.quote && r.quote.id) addKv(box, "Quote ID", String(r.quote.id));
    var agrId = (r.agreement && r.agreement.id) || rcpt.agreementId || null;
    if (agrId) {
      addKv(box, "Agreement", String(agrId));
      var agrEl = document.getElementById("kpi-agreement");
      if (agrEl) agrEl.textContent = String(agrId);
    }
    var total =
      r.totalMinor != null
        ? r.totalMinor
        : r.quote && r.quote.totalMinor != null
          ? r.quote.totalMinor
          : null;
    if (total != null) {
      var cur = r.currency || (r.quote && r.quote.currency) || "EUR";
      var fmt = (Number(total) / 100).toFixed(2) + " " + cur;
      addKv(box, "Total", fmt);
      var totalEl = document.getElementById("kpi-total");
      if (totalEl) totalEl.textContent = fmt;
    }
    if (rcpt.idempotencyKey || rcpt.lastIdempotencyKey) {
      addKv(
        box,
        "Idempotency",
        String(rcpt.idempotencyKey || rcpt.lastIdempotencyKey),
      );
    }
    if (rcpt.reloadedFromServer) addKv(box, "Source", "Server state reloaded");
    if (!box.childNodes.length) {
      addKv(box, "Status", "Executed via @veyndo/headless");
    }
  }

  window.addEventListener("message", function (ev) {
    var msg = ev.data || {};
    if (msg.type === "veyndo.headless.result" && pendingCalls[msg.requestId]) {
      var cb = pendingCalls[msg.requestId];
      delete pendingCalls[msg.requestId];
      if (msg.error) {
        setStatus("err", "Error");
        cb.reject(new Error(msg.error));
      } else {
        var qid =
          msg.receipt &&
          msg.receipt.result &&
          msg.receipt.result.quote &&
          msg.receipt.result.quote.id;
        if (qid) lastQuoteId = qid;
        setStatus("ok", "Verified");
        cb.resolve(msg.receipt);
      }
    } else if (msg.type === "veyndo.headless.actionSpace") {
      if (msg.lastQuoteId) lastQuoteId = msg.lastQuoteId;
      if (Array.isArray(msg.actions)) renderActions(msg.actions);
      if (
        msg.reloadedFromServer &&
        (msg.persistedAgreementId ||
          msg.persistedLedger ||
          msg.lastIdempotencyKey)
      ) {
        var snap = {
          reloadedFromServer: true,
          lastOperation: msg.lastOperation || null,
          lastIdempotencyKey: msg.lastIdempotencyKey || null,
          agreementId: msg.persistedAgreementId || null,
          ledger: msg.persistedLedger || null,
        };
        document.getElementById("receipt-out").textContent = JSON.stringify(
          snap,
          null,
          2,
        );
        renderReceiptSummary(snap);
        setStatus("ok", "Synced");
      }
    }
  });

  function renderActions(list) {
    var root = document.getElementById("actions-root");
    if (!root) return;
    root.innerHTML = "";
    var head = document.createElement("div");
    head.className = "vy-panel-head";
    var h2 = document.createElement("h2");
    h2.textContent = "Interactive Workspace";
    var execList = list.filter(function (a) {
      return a && a.executable;
    });
    var sub = document.createElement("span");
    sub.className = "vy-muted";
    sub.textContent = execList.length + " actions bound";
    head.appendChild(h2);
    head.appendChild(sub);
    root.appendChild(head);
    var kpi = document.getElementById("kpi-actions");
    if (kpi) kpi.textContent = String(execList.length);
    if (!execList.length) {
      var empty = document.createElement("div");
      empty.className = "vy-empty";
      empty.textContent = "No executable actions advertised by the host yet.";
      root.appendChild(empty);
      return;
    }
    var grid = document.createElement("div");
    grid.className = "vy-actions-grid";
    execList.forEach(function (act) {
      var card = document.createElement("article");
      card.className = "vy-action-card";
      var top = document.createElement("div");
      var stage = document.createElement("div");
      stage.className = "vy-stage";
      stage.textContent = String(act.verb || "action").replace(/_/g, " ");
      var title = document.createElement("h3");
      title.textContent = act.title || act.verb;
      top.appendChild(stage);
      top.appendChild(title);
      card.appendChild(top);
      var draft = Object.assign({}, act.defaults || {});
      var keys = Object.keys(draft);
      if (keys.length) {
        var fields = document.createElement("div");
        fields.className = "vy-fields";
        keys.forEach(function (k) {
          var val = draft[k];
          var isBool = typeof val === "boolean";
          var lbl = document.createElement("label");
          lbl.className = isBool ? "vy-field-check" : "vy-field";
          var span = document.createElement("span");
          span.textContent = k
            .replace(/([a-z])([A-Z])/g, "$1 $2")
            .replace(/^./, function (c) {
              return c.toUpperCase();
            });
          var inp = document.createElement("input");
          inp.type =
            typeof val === "number" ? "number" : isBool ? "checkbox" : "text";
          if (isBool) inp.checked = Boolean(val);
          else inp.value = val == null ? "" : String(val);
          inp.addEventListener("input", function () {
            draft[k] =
              inp.type === "number"
                ? Number(inp.value)
                : isBool
                  ? inp.checked
                  : inp.value;
          });
          lbl.appendChild(span);
          lbl.appendChild(inp);
          fields.appendChild(lbl);
        });
        card.appendChild(fields);
      }
      var btn = document.createElement("button");
      btn.className = "vy-btn";
      btn.type = "button";
      btn.setAttribute("data-action-id", act.actionId);
      btn.textContent = act.title || act.verb;
      btn.addEventListener("click", function () {
        btn.disabled = true;
        callHost(act.verb, act.actionId, draft)
          .then(function (rcpt) {
            document.getElementById("receipt-out").textContent = JSON.stringify(
              rcpt,
              null,
              2,
            );
            renderReceiptSummary(rcpt);
          })
          .catch(function (err) {
            document.getElementById("receipt-out").textContent =
              "ERROR: " + err.message;
            var box = document.getElementById("receipt-summary");
            if (box) {
              box.innerHTML = "";
              addKv(box, "Error", err.message);
            }
          })
          .finally(function () {
            btn.disabled = false;
          });
      });
      card.appendChild(btn);
      grid.appendChild(card);
    });
    root.appendChild(grid);
  }

  var bar = document.getElementById("studio-bar");
  if (bar) {
    bar.addEventListener("submit", function (ev) {
      ev.preventDefault();
      var inp = document.getElementById("studio-input");
      var text = inp && inp.value.trim();
      if (!text) return;
      window.parent.postMessage(
        { type: "veyndo.studio.propose", region: "headline", instruction: text },
        "*",
      );
      setStatus("", "Edit proposed");
      inp.value = "";
    });
  }
  renderActions(INITIAL_ACTIONS);
})();
