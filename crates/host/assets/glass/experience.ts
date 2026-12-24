/** Runtime of a standard Glass experience: localized actions, receipts and the merchant-only design dock. Compiled to experience.js by scripts/glass/runtime.mjs. */
import {
  createFrameBridge,
  formatMinorUnits,
  isCurrency,
  readFrameData,
  type FrameAction,
  type FrameHostState,
  type OperationReceipt,
} from "@veyndo/headless";

type Labels = Record<string, string>;
type Text = {
  lang: string;
  labels: Labels;
  verbs: Labels;
  fields: Labels;
  regions: Labels;
};
type Operation = { operation: string };
type Fields = Record<string, unknown>;

const text = readFrameData<Text>("vy-text", { lang: "en", labels: {}, verbs: {}, fields: {}, regions: {} });
const operations = readFrameData<Operation[]>("vy-operations", []);
const label = (key: string) => text.labels[key] ?? key;
const element = (id: string) => document.getElementById(id);
let lastQuoteId: string | null = null;

function write(id: string, value: string) {
  const target = element(id);
  if (target) target.textContent = value;
}

function node(tag: string, className = "", content = "") {
  const created = document.createElement(tag);
  if (className) created.className = className;
  if (content) created.textContent = content;
  return created;
}

function setStatus(kind: "" | "ok" | "err", key: string) {
  const dot = element("status-dot");
  if (dot) dot.className = `vy-dot ${kind}`;
  write("status-label", label(key));
  write("receipt-badge", label(key));
}

/** The offer or evaluator an action is about, as its identifier names it. */
function subject(action: FrameAction): string {
  const [, tail] = action.actionId.split(/:(.*)/s);
  if (tail) return tail;
  return action.actionId.startsWith("eis.port.") ? action.actionId.slice("eis.port.".length) : "";
}

function actionTitle(action: FrameAction): string {
  const name = text.verbs[action.verb] ?? action.title ?? action.verb;
  const about = subject(action);
  return about ? `${name}: ${about}` : name;
}

function fieldLabel(path: string): string {
  const key = path.split(".").pop() ?? path;
  return text.fields[key] ?? key.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/^./, (c) => c.toUpperCase());
}

function row(box: HTMLElement, key: string, value: string) {
  const line = node("div", "vy-kv");
  line.append(node("span", "", key), node("strong", "", value));
  box.append(line);
}

function entry(source: Fields, key: string): Fields {
  const value = source[key];
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Fields) : {};
}

function renderReceipt(receipt: Fields) {
  write("receipt-out", JSON.stringify(receipt, null, 2));
  const box = element("receipt-summary");
  if (!box) return;
  box.replaceChildren();
  const result = receipt.result ? entry(receipt, "result") : receipt;
  const quote = entry(result, "quote");
  if (quote.id) row(box, label("quoteId"), String(quote.id));
  const agreement = entry(result, "agreement").id ?? receipt.agreementId;
  if (agreement) {
    row(box, label("agreement"), String(agreement));
    write("kpi-agreement", String(agreement));
  }
  const total = result.totalMinor ?? quote.totalMinor;
  const currency = result.currency ?? quote.currency ?? quote.unit;
  if (total != null && currency) {
    const amount = formatMinorUnits(Number(total), String(currency), text.lang);
    row(box, label("total"), amount);
    write("kpi-total", amount);
  }
  const key = receipt.idempotencyKey ?? receipt.lastIdempotencyKey;
  if (key) row(box, label("idempotency"), String(key));
  if (receipt.reloadedFromServer) row(box, label("source"), label("reloadedFromServer"));
  if (!box.childNodes.length) row(box, label("status"), label("executed"));
}

function renderFailure(message: string) {
  setStatus("err", "error");
  write("receipt-out", `ERROR: ${message}`);
  const box = element("receipt-summary");
  if (!box) return;
  box.replaceChildren();
  row(box, label("error"), message);
}

/** Amounts are typed in the currency's smallest unit; the hint shows what the shop will read. */
function amountHint(draft: Fields, path: string[]): string {
  const holder = path.slice(0, -1).reduce(entry, draft);
  const value = holder[path[path.length - 1]];
  const currency = holder.currency;
  if (!/Minor$/.test(path[path.length - 1]) || typeof value !== "number" || typeof currency !== "string") return "";
  return isCurrency(currency) ? formatMinorUnits(value, currency, text.lang) : "";
}

function inputField(draft: Fields, path: string[], value: string | number | boolean | null, refresh: () => void) {
  const flag = typeof value === "boolean";
  const line = node("label", flag ? "vy-field-check" : "vy-field");
  const input = document.createElement("input");
  input.type = flag ? "checkbox" : typeof value === "number" ? "number" : "text";
  if (flag) input.checked = value;
  else input.value = value == null ? "" : String(value);
  const hint = node("small");
  hint.dataset.hint = path.join(".");
  input.addEventListener("input", () => {
    const holder = path.slice(0, -1).reduce((at, key) => at[key] as Fields, draft);
    holder[path[path.length - 1]] = flag ? input.checked : input.type === "number" ? Number(input.value) : input.value;
    refresh();
  });
  line.append(node("span", "", fieldLabel(path.join("."))), input, hint);
  return line;
}

function actionFields(draft: Fields): HTMLElement {
  const box = node("div", "vy-fields");
  const refresh = () => {
    for (const hint of box.querySelectorAll<HTMLElement>("[data-hint]")) {
      hint.textContent = amountHint(draft, (hint.dataset.hint ?? "").split("."));
    }
  };
  const add = (source: Fields, path: string[]) => {
    for (const [key, value] of Object.entries(source)) {
      if (value && typeof value === "object") {
        if (!Array.isArray(value)) add(value as Fields, [...path, key]);
      } else {
        box.append(inputField(draft, [...path, key], (value ?? null) as string | number | boolean | null, refresh));
      }
    }
  };
  add(draft, []);
  refresh();
  return box;
}

function card(verb: string, title: string): HTMLElement {
  const box = node("article", "vy-action-card");
  box.dataset.operation = verb;
  const head = node("div");
  head.append(node("div", "vy-stage", text.verbs[verb] ?? verb.replace(/_/g, " ")), node("h3", "", title));
  box.append(head);
  return box;
}

function actionButton(action: FrameAction, title: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "vy-btn";
  button.type = "button";
  button.dataset.actionId = action.actionId;
  button.textContent = title;
  return button;
}

function actionCard(action: FrameAction): HTMLElement {
  const title = actionTitle(action);
  const box = card(action.verb, title);
  const draft = structuredClone(action.defaults ?? {}) as Fields;
  const fields = actionFields(draft);
  if (fields.childNodes.length) box.append(fields);
  const button = actionButton(action, title);
  button.addEventListener("click", () => void run(action, draft, button));
  box.append(button);
  return box;
}

/** A mandatory action the host does not offer right now stays visible with its reason. */
function unavailableCard(verb: string): HTMLElement {
  const title = text.verbs[verb] ?? verb;
  const box = card(verb, title);
  const button = actionButton({ actionId: `${verb}:unavailable`, verb, title }, title);
  button.setAttribute("aria-disabled", "true");
  button.addEventListener("click", () => renderFailure(label("unavailableReason")));
  box.append(node("p", "vy-unavailable", label("unavailable")), button);
  return box;
}

function renderActions(list: FrameAction[]) {
  const root = element("actions-root");
  if (!root) return;
  const offered = list.filter((action) => action?.executable);
  const missing = operations.map((o) => o.operation).filter((verb) => !offered.some((action) => action.verb === verb));
  const head = node("div", "vy-panel-head");
  head.append(
    node("h2", "", label("workspace")),
    node("span", "vy-muted", label("actionsBound").replace("{count}", String(offered.length))),
  );
  write("kpi-actions", String(offered.length));
  const grid = node("div", "vy-actions-grid");
  grid.append(...offered.map(actionCard), ...missing.map(unavailableCard));
  root.replaceChildren(head, grid.childNodes.length ? grid : node("div", "vy-empty", label("noActions")));
}

async function run(action: FrameAction, draft: Fields, button: HTMLButtonElement) {
  const args = structuredClone(draft);
  if (action.verb === "commit_agreement" && !args.quoteId && lastQuoteId) args.quoteId = lastQuoteId;
  button.disabled = true;
  setStatus("", "running");
  try {
    const receipt: OperationReceipt = await bridge.execute(action, args);
    const quote = entry(entry(receipt as unknown as Fields, "result"), "quote").id;
    if (quote) lastQuoteId = String(quote);
    setStatus("ok", "verified");
    renderReceipt(receipt as unknown as Fields);
  } catch (error) {
    renderFailure(error instanceof Error ? error.message : String(error));
  } finally {
    button.disabled = false;
    button.focus();
  }
}

function restore(state: FrameHostState) {
  if (state.lastQuoteId) lastQuoteId = state.lastQuoteId;
  if (Array.isArray(state.actions)) renderActions(state.actions);
  if (!state.reloadedFromServer) return;
  if (!state.persistedAgreementId && !state.persistedLedger && !state.lastIdempotencyKey) return;
  renderReceipt({
    reloadedFromServer: true,
    lastOperation: state.lastOperation ?? null,
    lastIdempotencyKey: state.lastIdempotencyKey ?? null,
    agreementId: state.persistedAgreementId ?? null,
    ledger: state.persistedLedger ?? null,
  });
  setStatus("ok", "synced");
}

/** Only the merchant preview opens the dock; buyers never see it. */
function openDock() {
  const dock = element("studio-bar");
  const choice = element("studio-region") as HTMLSelectElement | null;
  const input = element("studio-input") as HTMLInputElement | null;
  const shell = document.querySelector<HTMLElement>(".vy-shell");
  if (!dock || !choice || !input || !shell || !dock.hidden) return;
  const regions = [...shell.querySelectorAll<HTMLElement>("[data-region]")];
  choice.replaceChildren(
    ...regions.map((region) => {
      const name = region.dataset.region ?? "";
      return new Option(text.regions[name] ?? name, name);
    }),
  );
  const select = (name: string) => {
    choice.value = name;
    for (const region of regions) region.dataset.selected = String(region.dataset.region === name);
  };
  const submit = () => {
    const instruction = input.value.trim();
    if (!instruction || !choice.value) return;
    bridge.propose(choice.value, instruction);
    setStatus("", "editProposed");
    input.value = "";
  };
  choice.addEventListener("change", () => select(choice.value));
  shell.addEventListener("click", (event) => {
    const region = (event.target as Element).closest<HTMLElement>("[data-region]");
    if (region?.dataset.region) select(region.dataset.region);
  });
  // The frame's policy forbids form submission, so the dock is no form.
  element("studio-submit")?.addEventListener("click", submit);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.isComposing) submit();
  });
  shell.dataset.studio = "on";
  dock.hidden = false;
  select(choice.options[0]?.value ?? "");
}

const bridge = createFrameBridge({ onState: restore, onMerchantPreview: openDock });
renderActions(readFrameData<FrameAction[]>("vy-actions", []));
