"use strict";
(()=>{const modules={
0:function(require,exports,module){
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const headless_1 = require(1);
const text = (0, headless_1.readFrameData)("vy-text", { lang: "en", labels: {}, verbs: {}, fields: {}, regions: {} });
const operations = (0, headless_1.readFrameData)("vy-operations", []);
const label = (key) => text.labels[key] ?? key;
const element = (id) => document.getElementById(id);
let lastQuoteId = null;
function write(id, value) {
    const target = element(id);
    if (target)
        target.textContent = value;
}
function node(tag, className = "", content = "") {
    const created = document.createElement(tag);
    if (className)
        created.className = className;
    if (content)
        created.textContent = content;
    return created;
}
function setStatus(kind, key) {
    const dot = element("status-dot");
    if (dot)
        dot.className = `vy-dot ${kind}`;
    write("status-label", label(key));
    write("receipt-badge", label(key));
}
function subject(action) {
    const [, tail] = action.actionId.split(/:(.*)/s);
    if (tail)
        return tail;
    return action.actionId.startsWith("eis.port.") ? action.actionId.slice("eis.port.".length) : "";
}
function actionTitle(action) {
    const name = text.verbs[action.verb] ?? action.title ?? action.verb;
    const about = subject(action);
    return about ? `${name}: ${about}` : name;
}
function fieldLabel(path) {
    const key = path.split(".").pop() ?? path;
    return text.fields[key] ?? key.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/^./, (c) => c.toUpperCase());
}
function row(box, key, value) {
    const line = node("div", "vy-kv");
    line.append(node("span", "", key), node("strong", "", value));
    box.append(line);
}
function entry(source, key) {
    const value = source[key];
    return value && typeof value === "object" && !Array.isArray(value) ? value : {};
}
function renderReceipt(receipt) {
    write("receipt-out", JSON.stringify(receipt, null, 2));
    const box = element("receipt-summary");
    if (!box)
        return;
    box.replaceChildren();
    const result = receipt.result ? entry(receipt, "result") : receipt;
    const quote = entry(result, "quote");
    if (quote.id)
        row(box, label("quoteId"), String(quote.id));
    const agreement = entry(result, "agreement").id ?? receipt.agreementId;
    if (agreement) {
        row(box, label("agreement"), String(agreement));
        write("kpi-agreement", String(agreement));
    }
    const total = result.totalMinor ?? quote.totalMinor;
    const currency = result.currency ?? quote.currency ?? quote.unit;
    if (total != null && currency) {
        const amount = (0, headless_1.formatMinorUnits)(Number(total), String(currency), text.lang);
        row(box, label("total"), amount);
        write("kpi-total", amount);
    }
    const key = receipt.idempotencyKey ?? receipt.lastIdempotencyKey;
    if (key)
        row(box, label("idempotency"), String(key));
    if (receipt.reloadedFromServer)
        row(box, label("source"), label("reloadedFromServer"));
    if (!box.childNodes.length)
        row(box, label("status"), label("executed"));
}
function renderFailure(message) {
    setStatus("err", "error");
    write("receipt-out", `ERROR: ${message}`);
    const box = element("receipt-summary");
    if (!box)
        return;
    box.replaceChildren();
    row(box, label("error"), message);
}
function amountHint(draft, path) {
    const holder = path.slice(0, -1).reduce(entry, draft);
    const value = holder[path[path.length - 1]];
    const currency = holder.currency;
    if (!/Minor$/.test(path[path.length - 1]) || typeof value !== "number" || typeof currency !== "string")
        return "";
    return (0, headless_1.isCurrency)(currency) ? (0, headless_1.formatMinorUnits)(value, currency, text.lang) : "";
}
function inputField(draft, path, value, refresh) {
    const flag = typeof value === "boolean";
    const line = node("label", flag ? "vy-field-check" : "vy-field");
    const input = document.createElement("input");
    input.type = flag ? "checkbox" : typeof value === "number" ? "number" : "text";
    if (flag)
        input.checked = value;
    else
        input.value = value == null ? "" : String(value);
    const hint = node("small");
    hint.dataset.hint = path.join(".");
    input.addEventListener("input", () => {
        const holder = path.slice(0, -1).reduce((at, key) => at[key], draft);
        holder[path[path.length - 1]] = flag ? input.checked : input.type === "number" ? Number(input.value) : input.value;
        refresh();
    });
    line.append(node("span", "", fieldLabel(path.join("."))), input, hint);
    return line;
}
function actionFields(draft) {
    const box = node("div", "vy-fields");
    const refresh = () => {
        for (const hint of box.querySelectorAll("[data-hint]")) {
            hint.textContent = amountHint(draft, (hint.dataset.hint ?? "").split("."));
        }
    };
    const add = (source, path) => {
        for (const [key, value] of Object.entries(source)) {
            if (value && typeof value === "object") {
                if (!Array.isArray(value))
                    add(value, [...path, key]);
            }
            else {
                box.append(inputField(draft, [...path, key], (value ?? null), refresh));
            }
        }
    };
    add(draft, []);
    refresh();
    return box;
}
function card(verb, title) {
    const box = node("article", "vy-action-card");
    box.dataset.operation = verb;
    const head = node("div");
    head.append(node("div", "vy-stage", text.verbs[verb] ?? verb.replace(/_/g, " ")), node("h3", "", title));
    box.append(head);
    return box;
}
function actionButton(action, title) {
    const button = document.createElement("button");
    button.className = "vy-btn";
    button.type = "button";
    button.dataset.actionId = action.actionId;
    button.textContent = title;
    return button;
}
function actionCard(action) {
    const title = actionTitle(action);
    const box = card(action.verb, title);
    const draft = structuredClone(action.defaults ?? {});
    const fields = actionFields(draft);
    if (fields.childNodes.length)
        box.append(fields);
    const button = actionButton(action, title);
    button.addEventListener("click", () => void run(action, draft, button));
    box.append(button);
    return box;
}
function unavailableCard(verb) {
    const title = text.verbs[verb] ?? verb;
    const box = card(verb, title);
    const button = actionButton({ actionId: `${verb}:unavailable`, verb, title }, title);
    button.setAttribute("aria-disabled", "true");
    button.addEventListener("click", () => renderFailure(label("unavailableReason")));
    box.append(node("p", "vy-unavailable", label("unavailable")), button);
    return box;
}
function renderActions(list) {
    const root = element("actions-root");
    if (!root)
        return;
    const offered = list.filter((action) => action?.executable);
    const missing = operations.map((o) => o.operation).filter((verb) => !offered.some((action) => action.verb === verb));
    const head = node("div", "vy-panel-head");
    head.append(node("h2", "", label("workspace")), node("span", "vy-muted", label("actionsBound").replace("{count}", String(offered.length))));
    write("kpi-actions", String(offered.length));
    const grid = node("div", "vy-actions-grid");
    grid.append(...offered.map(actionCard), ...missing.map(unavailableCard));
    root.replaceChildren(head, grid.childNodes.length ? grid : node("div", "vy-empty", label("noActions")));
}
async function run(action, draft, button) {
    const args = structuredClone(draft);
    if (action.verb === "commit_agreement" && !args.quoteId && lastQuoteId)
        args.quoteId = lastQuoteId;
    button.disabled = true;
    setStatus("", "running");
    try {
        const receipt = await bridge.execute(action, args);
        const quote = entry(entry(receipt, "result"), "quote").id;
        if (quote)
            lastQuoteId = String(quote);
        setStatus("ok", "verified");
        renderReceipt(receipt);
    }
    catch (error) {
        renderFailure(error instanceof Error ? error.message : String(error));
    }
    finally {
        button.disabled = false;
        button.focus();
    }
}
function restore(state) {
    if (state.lastQuoteId)
        lastQuoteId = state.lastQuoteId;
    if (Array.isArray(state.actions))
        renderActions(state.actions);
    if (!state.reloadedFromServer)
        return;
    if (!state.persistedAgreementId && !state.persistedLedger && !state.lastIdempotencyKey)
        return;
    renderReceipt({
        reloadedFromServer: true,
        lastOperation: state.lastOperation ?? null,
        lastIdempotencyKey: state.lastIdempotencyKey ?? null,
        agreementId: state.persistedAgreementId ?? null,
        ledger: state.persistedLedger ?? null,
    });
    setStatus("ok", "synced");
}
function openDock() {
    const dock = element("studio-bar");
    const choice = element("studio-region");
    const input = element("studio-input");
    const shell = document.querySelector(".vy-shell");
    if (!dock || !choice || !input || !shell || !dock.hidden)
        return;
    const regions = [...shell.querySelectorAll("[data-region]")];
    choice.replaceChildren(...regions.map((region) => {
        const name = region.dataset.region ?? "";
        return new Option(text.regions[name] ?? name, name);
    }));
    const select = (name) => {
        choice.value = name;
        for (const region of regions)
            region.dataset.selected = String(region.dataset.region === name);
    };
    const submit = () => {
        const instruction = input.value.trim();
        if (!instruction || !choice.value)
            return;
        bridge.propose(choice.value, instruction);
        setStatus("", "editProposed");
        input.value = "";
    };
    choice.addEventListener("change", () => select(choice.value));
    shell.addEventListener("click", (event) => {
        const region = event.target.closest("[data-region]");
        if (region?.dataset.region)
            select(region.dataset.region);
    });
    element("studio-submit")?.addEventListener("click", submit);
    input.addEventListener("keydown", (event) => {
        if (event.key === "Enter" && !event.isComposing)
            submit();
    });
    shell.dataset.studio = "on";
    dock.hidden = false;
    select(choice.options[0]?.value ?? "");
}
const bridge = (0, headless_1.createFrameBridge)({ onState: restore, onMerchantPreview: openDock });
renderActions((0, headless_1.readFrameData)("vy-actions", []));
},
1:function(require,exports,module){
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.EIS_VERBS = exports.HEADLESS_SDK_VERSION = exports.readFrameData = exports.createFrameBridge = exports.formatMinorUnits = exports.isCurrency = exports.currencyDecimals = void 0;
exports.createHeadlessClient = createHeadlessClient;
var money_ts_1 = require(2);
Object.defineProperty(exports, "currencyDecimals", { enumerable: true, get: function () { return money_ts_1.currencyDecimals; } });
Object.defineProperty(exports, "isCurrency", { enumerable: true, get: function () { return money_ts_1.isCurrency; } });
Object.defineProperty(exports, "formatMinorUnits", { enumerable: true, get: function () { return money_ts_1.formatMinorUnits; } });
var frame_ts_1 = require(3);
Object.defineProperty(exports, "createFrameBridge", { enumerable: true, get: function () { return frame_ts_1.createFrameBridge; } });
Object.defineProperty(exports, "readFrameData", { enumerable: true, get: function () { return frame_ts_1.readFrameData; } });
exports.HEADLESS_SDK_VERSION = "1.0.0";
exports.EIS_VERBS = [
    "inspect_project_lock",
    "discover_offers",
    "inspect_action_space",
    "read_ledger_statement",
    "reserve_allocation",
    "request_quote",
    "commit_agreement",
    "propose_amendment",
    "accept_amendment",
    "submit_attestation",
    "record_meter_reading",
    "close_billing_period",
    "approve_mandate_action",
    "reconcile_effect",
];
const FORBIDDEN_CLIENT_KEYS = new Set([
    "secret",
    "secrets",
    "webhookSecret",
    "apiKey",
    "privateKey",
    "password",
    "priceOverrideMinor",
    "forceTotalMinor",
]);
function assertSafeClientPayload(args) {
    for (const key of Object.keys(args)) {
        if (FORBIDDEN_CLIENT_KEYS.has(key)) {
            throw new Error(`@veyndo/headless refused unsafe client field "${key}"`);
        }
    }
}
function createHeadlessClient(config) {
    let state = {
        phase: "idle",
        actionSpace: null,
        lastReceipt: null,
        error: null,
    };
    const listeners = new Set();
    const emit = (patch) => {
        state = { ...state, ...patch };
        for (const listener of listeners) {
            listener(state);
        }
    };
    const sessionHeaders = () => {
        const h = { "x-tenant": config.session.tenant };
        if (config.session.principalId)
            h["x-principal-id"] = config.session.principalId;
        if (config.session.bearerToken)
            h.Authorization = `Bearer ${config.session.bearerToken}`;
        if (config.session.customerToken)
            h["x-customer-token"] = config.session.customerToken;
        return h;
    };
    const isStorefront = config.surfaceMode === "storefront";
    const prefix = isStorefront ? "/store-api/commerce/eis" : "/api/merchant/commerce/eis";
    return {
        getSnapshot() {
            return state;
        },
        subscribe(listener) {
            listeners.add(listener);
            return () => {
                listeners.delete(listener);
            };
        },
        async inspectActionSpace(opts) {
            emit({ phase: "pending", error: null });
            const params = new URLSearchParams();
            if (opts?.agreementId)
                params.set("agreementId", opts.agreementId);
            const pid = opts?.principalId ?? config.session.principalId;
            if (pid)
                params.set("principalId", pid);
            if (opts?.role ?? config.session.role)
                params.set("role", String(opts?.role ?? config.session.role));
            const qs = params.toString();
            try {
                const res = (await config.transport(`${prefix}/action-space${qs ? `?${qs}` : ""}`, undefined, "GET", sessionHeaders()));
                emit({ phase: "settled", actionSpace: res, error: null });
                return res;
            }
            catch (err) {
                const msg = err instanceof Error ? err.message : String(err);
                emit({ phase: "error", error: msg });
                throw err;
            }
        },
        async queryVerb(verb, args = {}) {
            assertSafeClientPayload(args);
            if (isStorefront) {
                return this.executeVerb(verb, args);
            }
            emit({ phase: "pending", error: null });
            try {
                const receipt = (await config.transport(`${prefix}/query`, {
                    verb,
                    args,
                    principalId: config.session.principalId,
                    role: config.session.role,
                }, "POST", sessionHeaders()));
                emit({ phase: "settled", lastReceipt: receipt, error: null });
                return receipt;
            }
            catch (err) {
                const msg = err instanceof Error ? err.message : String(err);
                emit({ phase: "error", error: msg });
                throw err;
            }
        },
        async executeVerb(verb, args = {}, idempotencyKey) {
            assertSafeClientPayload(args);
            const idem = idempotencyKey ??
                `hl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
            emit({ phase: "optimistic", error: null });
            try {
                const receipt = (await config.transport(`${prefix}/execute`, {
                    verb,
                    args,
                    idempotencyKey: idem,
                    principalId: config.session.principalId,
                    role: config.session.role,
                }, "POST", sessionHeaders()));
                emit({ phase: "settled", lastReceipt: receipt, error: null });
                return receipt;
            }
            catch (err) {
                const msg = err instanceof Error ? err.message : String(err);
                emit({ phase: "error", error: msg });
                throw err;
            }
        },
        async discoverAndExecute(selector, args = {}, opts) {
            const space = await this.inspectActionSpace({ agreementId: opts?.agreementId });
            const entry = space.actions.find((a) => a.actionId === selector || a.mcpToolName === selector || a.verb === selector);
            if (!entry) {
                const blocked = space.blockedActions.find((a) => a.actionId === selector || a.mcpToolName === selector || a.verb === selector);
                throw new Error(blocked
                    ? blocked.denialReason ?? `Action "${selector}" is blocked`
                    : `Action "${selector}" not found in ActionSpace`);
            }
            if (!entry.permitted || !entry.executable) {
                throw new Error(entry.denialReason ?? `Action "${selector}" not permitted`);
            }
            const merged = { ...(entry.defaults ?? {}), ...args };
            const targetVerb = entry.mcpToolName.startsWith("eis.port.") ? entry.mcpToolName : entry.verb;
            return this.executeVerb(targetVerb, merged, opts?.idempotencyKey);
        },
        async fetchActiveExperience(surface = "storefront") {
            const endpoint = isStorefront
                ? `/store-api/commerce/glass/active?surface=${encodeURIComponent(surface)}`
                : `/api/merchant/commerce/glass/active?surface=${encodeURIComponent(surface)}`;
            return (await config.transport(endpoint, undefined, "GET", sessionHeaders()));
        },
    };
}
},
2:function(require,exports,module){
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.isCurrency = isCurrency;
exports.currencyDecimals = currencyDecimals;
exports.formatMinorUnits = formatMinorUnits;
let known;
function isCurrency(unit) {
    known ??= new Set(Intl.supportedValuesOf("currency"));
    return known.has(unit.trim().toUpperCase());
}
const MINOR_DIGITS = {
    0: "BIF CLP DJF GNF JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF",
    3: "BHD IQD JOD KWD LYD OMR TND",
    4: "CLF UYW",
};
function currencyDecimals(currency) {
    const code = currency.trim().toUpperCase();
    const digits = Object.entries(MINOR_DIGITS).find(([, codes]) => codes.split(" ").includes(code));
    return digits ? Number(digits[0]) : 2;
}
function formatMinorUnits(amountMinor, unit, locale = "en-US") {
    const safeMinor = Number.isFinite(amountMinor) ? Math.trunc(amountMinor) : 0;
    if (!isCurrency(unit))
        return `${safeMinor} ${unit}`;
    const currency = unit.trim().toUpperCase();
    const digits = currencyDecimals(currency);
    return new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
        minimumFractionDigits: digits,
        maximumFractionDigits: digits,
    }).format(safeMinor / 10 ** digits);
}
},
3:function(require,exports,module){
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.readFrameData = readFrameData;
exports.createFrameBridge = createFrameBridge;
function readFrameData(id, fallback) {
    try {
        return JSON.parse(document.getElementById(id)?.textContent || "null") ?? fallback;
    }
    catch {
        return fallback;
    }
}
function createFrameBridge(handlers = {}) {
    const pending = new Map();
    const post = (message) => window.parent.postMessage(message, "*");
    window.addEventListener("message", (event) => {
        if (event.source !== window.parent)
            return;
        const message = (event.data ?? {});
        if (message.type === "veyndo.headless.result") {
            const call = pending.get(String(message.requestId));
            if (!call)
                return;
            pending.delete(String(message.requestId));
            if (message.error)
                call.reject(new Error(String(message.error)));
            else
                call.resolve(message.receipt);
        }
        else if (message.type === "veyndo.headless.actionSpace") {
            handlers.onState?.(message);
        }
        else if (message.type === "veyndo.studio.host" && message.mode === "merchant") {
            handlers.onMerchantPreview?.();
        }
    });
    return {
        execute(action, args) {
            const requestId = `req-${Math.random().toString(36).slice(2)}`;
            return new Promise((resolve, reject) => {
                pending.set(requestId, { resolve, reject });
                post({ type: "veyndo.headless.exec", requestId, verb: action.verb, actionId: action.actionId, args });
            });
        },
        propose(region, instruction) {
            post({ type: "veyndo.studio.propose", region, instruction });
        },
    };
}
}
};const loaded={};const load=(id)=>{if(!loaded[id]){loaded[id]={exports:{}};modules[id](load,loaded[id].exports,loaded[id]);}return loaded[id].exports;};load(0);})();
