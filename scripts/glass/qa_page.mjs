/** What the quality runner checks on one opened page: layout, accessibility and a walk with the keyboard alone. */
import fs from "node:fs";
import path from "node:path";
import { ROOT } from "../locked/container.mjs";

const AXE = path.join(ROOT, "frontend/node_modules/axe-core/axe.min.js");
export const AXE_VERSION = JSON.parse(fs.readFileSync(path.join(path.dirname(AXE), "package.json"), "utf8")).version;

/** Violations axe finds in a page or frame, or in one part of it. */
export async function accessibility(frame, within = "html") {
  // The library is run by the driver, not added to the page, so a page that forbids inline scripts is measured too.
  await frame.evaluate(fs.readFileSync(AXE, "utf8"));
  return frame.evaluate(async (selector) => (await globalThis.axe.run(document.querySelector(selector))).violations.map(({ id, impact, nodes }) => ({
    id, impact, targets: nodes.slice(0, 3).map((node) => node.target.join(" ")),
  })), within);
}

/** Page on the shop's own origin that hosts the experience the way the storefront does and answers its actions with sample receipts. */
export function embed(frameUrl) {
  document.title = "Glass quality harness";
  document.body.replaceChildren();
  document.documentElement.style.cssText = document.body.style.cssText = "margin:0;background:#fff";
  const frame = Object.assign(document.createElement("iframe"), { id: "experience", title: "experience" });
  frame.setAttribute("sandbox", "allow-scripts");
  frame.style.cssText = "border:0;display:block;width:100vw;height:100vh";
  const after = Object.assign(document.createElement("button"), { id: "after", type: "button", textContent: "end" });
  after.style.cssText = "position:absolute;top:0;opacity:0;pointer-events:none";
  window.executed = [];
  window.addEventListener("message", (event) => {
    if (event.source !== frame.contentWindow || event.data?.type !== "veyndo.headless.exec") return;
    const { requestId, verb, actionId } = event.data;
    window.executed.push({ verb, actionId });
    const id = `sample-${window.executed.length}`;
    const quote = verb === "request_quote" ? { quote: { id, totalMinor: 123456, currency: "EUR" } } : {};
    frame.contentWindow.postMessage({ type: "veyndo.headless.result", requestId,
      receipt: { operation: verb, idempotencyKey: id, status: "succeeded", result: quote } }, "*");
  });
  document.body.append(frame, after);
  return new Promise((loaded) => {
    frame.addEventListener("load", () => loaded(), { once: true });
    frame.src = frameUrl;
  });
}

/** Runs in the frame: page overflow, clipped or overlapping controls. A closed popover has a box but is not shown. */
export function measureLayout() {
  const shown = (node) => {
    const box = node.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && node.checkVisibility({ visibilityProperty: true });
  };
  const name = (node) => `${node.tagName.toLowerCase()} '${(node.textContent || node.getAttribute("aria-label") || node.id).trim().slice(0, 40)}'`;
  const scrolls = (node) => {
    for (let at = node.parentElement; at && at !== document.body; at = at.parentElement) {
      if (/(auto|scroll)/.test(getComputedStyle(at).overflowX)) return true;
    }
    return false;
  };
  const width = document.documentElement.clientWidth;
  const everything = [...document.body.querySelectorAll("*")].filter(shown);
  const outside = everything.filter((node) => {
    const box = node.getBoundingClientRect();
    return (box.right > width + 1 || box.left < -1) && !scrolls(node);
  });
  const clipped = everything.filter((node) => {
    const style = getComputedStyle(node);
    return node.scrollWidth > node.clientWidth + 1 && style.overflowX === "hidden" && node.matches("button,a,h1,h2,h3,label,p,strong,small,span");
  });
  const controls = everything.filter((node) => node.matches("button,a[href],input,select,textarea,summary"));
  const overlapping = [];
  controls.forEach((one, at) => {
    for (const other of controls.slice(at + 1)) {
      if (one.contains(other) || other.contains(one)) continue;
      const [a, b] = [one.getBoundingClientRect(), other.getBoundingClientRect()];
      const x = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const y = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      if (x > 1 && y > 1) overlapping.push(`${name(one)} and ${name(other)}`);
    }
  });
  return {
    scrollWidth: document.documentElement.scrollWidth,
    width,
    overflow: document.documentElement.scrollWidth > width + 1 ? [`page (${document.documentElement.scrollWidth}px wide)`] : [],
    outside: [...outside, ...clipped].slice(0, 5).map(name),
    overlapping: overlapping.slice(0, 5),
    height: Math.max(document.documentElement.scrollHeight, document.body.scrollHeight),
    headings: [...document.querySelectorAll("h1")].filter(shown).length,
  };
}

/** Runs in the frame: numbers every control the keyboard has to reach and remembers how it looks without focus. */
function numberControls() {
  const selector = "a[href],button,input,select,textarea,summary,[tabindex]";
  const look = (node) => {
    const { outlineStyle, outlineWidth, boxShadow, borderColor, backgroundColor } = getComputedStyle(node);
    return JSON.stringify([outlineStyle === "none" ? "" : outlineWidth, boxShadow, borderColor, backgroundColor]);
  };
  window.__look = look;
  window.__plain = new Map();
  const reachable = [...document.querySelectorAll(selector)].filter((node) => {
    const box = node.getBoundingClientRect();
    return node.id !== "after" && !node.disabled && node.tabIndex >= 0 && box.width > 0 && box.height > 0 && node.checkVisibility({ visibilityProperty: true });
  });
  reachable.forEach((node, at) => {
    node.dataset.walk = String(at);
    window.__plain.set(String(at), look(node));
  });
  return reachable.length;
}

/** Runs in the frame: what has the focus right now. */
function focused() {
  const node = document.activeElement;
  if (!node || node === document.body || node === document.documentElement) return null;
  const at = node.dataset.walk ?? null;
  const holder = node.closest("[data-operation]");
  const button = node.matches("button,a[href],[role=button]");
  // The calendar button inside a date field takes the focus itself, and the browser draws its ring.
  const inner = node.matches("input") && !node.matches(":focus");
  return {
    at: at === null ? null : Number(at),
    visible: at === null ? false : inner || window.__look(node) !== window.__plain.get(at),
    operation: button ? (holder?.dataset.operation ?? null) : null,
    unavailable: node.getAttribute("aria-disabled") === "true",
    label: (node.getAttribute("aria-label") || node.labels?.[0]?.textContent || node.textContent || node.id || node.tagName).trim().slice(0, 60),
  };
}

const receiptText = () => document.querySelector("[data-testid=glass-receipt]")?.textContent ?? null;

/** Presses Enter on the focused control and reports whether the shop received the operation, or the page said why it cannot run. */
async function operate(page, frame, control) {
  const before = await page.evaluate(() => window.executed.length);
  const receiptBefore = await frame.evaluate(receiptText);
  await page.keyboard.press("Enter");
  for (let attempt = 0; attempt < 40; attempt += 1) {
    const call = await page.evaluate((from) => window.executed[from] ?? null, before);
    const receipt = await frame.evaluate(receiptText);
    const told = receipt === null || receipt !== receiptBefore;
    if (control.unavailable && receipt !== null && told) return { ok: call === null, available: false };
    if (call && told) return { ok: call.verb === control.operation, available: true };
    await page.waitForTimeout(50);
  }
  return { ok: false, available: !control.unavailable };
}

/** Walks through the page with Tab and Enter only, from before the frame until the focus leaves it again. */
export async function walkWithKeyboard(page, frame, operations) {
  const count = await frame.evaluate(numberControls);
  const order = [];
  const reached = new Map();
  const findings = [];
  await page.evaluate(() => {
    document.activeElement?.blur?.();
    window.getSelection()?.removeAllRanges();
  });
  let left = false;
  for (let step = 0; step < count * 2 + 20 && !left; step += 1) {
    await page.keyboard.press("Tab");
    left = await page.evaluate(() => document.activeElement?.id === "after");
    if (left) break;
    const control = await frame.evaluate(focused);
    if (!control) continue;
    order.push(control);
    if (!control.visible) findings.push(`the focus is not visible on '${control.label}'`);
    if (control.operation && operations.includes(control.operation) && !reached.get(control.operation)?.ok) {
      reached.set(control.operation, await operate(page, frame, control));
      // Running an action may move the focus; go on from the control that was operated.
      await frame.waitForFunction((at) => document.querySelector(`[data-walk="${at}"]:not([disabled])`), control.at);
      await frame.evaluate((at) => document.querySelector(`[data-walk="${at}"]`)?.focus(), control.at);
    }
  }
  if (!left) findings.push("the focus does not leave the page (keyboard trap)");
  const seen = new Set(order.map((control) => control.at));
  const missed = [...Array(count).keys()].filter((at) => !seen.has(at));
  if (missed.length) findings.push(`${missed.length} of ${count} controls cannot be reached with Tab`);
  const positions = order.map((control) => control.at).filter((at) => at !== null);
  if (positions.some((at, index) => index > 0 && at < positions[index - 1])) findings.push("the focus order does not follow the page");
  return {
    left,
    controls: count,
    order: order.map((control) => control.label),
    operations: operations.map((operation) => ({
      operation,
      byKeyboard: reached.get(operation)?.ok === true,
      available: reached.get(operation)?.available ?? false,
    })),
    findings: [...new Set(findings)],
  };
}
