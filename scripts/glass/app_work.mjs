/** App Studio work of the runner: builds a hook without network, or opens every view of a build in every language and size for the interface review. */
import { buildHook } from "../hooks/container.mjs";
import { sha256 } from "./container.mjs";
import { accessibility, AXE_VERSION, measureLayout, walkWithKeyboard } from "./qa_page.mjs";

const HEIGHTS = { 390: 844, 820: 1180, 1440: 900 };
const SETTLED = "[data-app-review=ready], [data-app-review=failed]";

/** Runs in the page: what the view says and which of its parts report a failure. */
function readView() {
  const view = document.querySelector("[data-app-review]");
  const text = (node) => node.textContent.replace(/\s+/g, " ").trim();
  return {
    state: view.dataset.appReview,
    digest: view.dataset.digest ?? null,
    language: document.documentElement.lang,
    // The heading names the view; what counts is what the view itself shows.
    texts: [...view.querySelectorAll(":scope > :not(.app-surface-heading) *")].filter((node) => !node.children.length && text(node) && node.checkVisibility({ visibilityProperty: true })).length,
    alerts: [...view.querySelectorAll("[role=alert]")].map(text).filter(Boolean),
  };
}

/** The keyboard walk ends on a control behind the view, as it would on the page around it. */
function addEnd() {
  const end = document.createElement("button");
  end.id = "after";
  end.textContent = "end";
  end.style.cssText = "position:absolute;top:0;left:0;opacity:0;pointer-events:none";
  document.body.append(end);
}

async function measureView(browser, base, work, surface, locale, width) {
  const context = await browser.newContext({ viewport: { width, height: HEIGHTS[width] ?? 900 }, deviceScaleFactor: 1, reducedMotion: "reduce", locale });
  try {
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(String(error.message ?? error).slice(0, 300)));
    const query = `&reviewSurface=${encodeURIComponent(surface)}&language=${locale}`;
    await page.goto(`${base}${work.page}${query}#app-review`, { waitUntil: "load" });
    await page.waitForSelector(SETTLED, { timeout: 30_000 });
    await page.waitForLoadState("networkidle");
    const view = await page.evaluate(readView);
    if (view.state !== "ready" || view.digest !== work.request.digest) throw new Error(`the page did not open ${surface} of ${work.request.digest}`);
    const layout = await page.evaluate(measureLayout);
    const violations = await accessibility(page, "[data-app-review]");
    const png = await page.screenshot({ fullPage: true, animations: "disabled" });
    await page.evaluate(addEnd);
    const walk = await walkWithKeyboard(page, page.mainFrame(), []);
    return {
      surface, locale, width, language: view.language, texts: view.texts,
      errors: [...errors, ...view.alerts],
      overflow: [...new Set([...layout.overflow, ...layout.outside])],
      overlapping: layout.overlapping,
      violations: violations.map(({ id, impact, targets }) => ({ id, impact: impact ?? "minor", targets })),
      keyboard: walk.findings, controls: walk.controls, screenshotSha256: sha256(png),
    };
  } finally {
    await context.close();
  }
}

async function measureViews(work, { base, chromium, browserPath }) {
  const response = await fetch(base + work.data, { headers: { "x-tenant": work.tenant } });
  if (!response.ok) throw new Error(`the review page answered ${response.status}`);
  const { digest, surfaces } = await response.json();
  const browser = await chromium.launch({ executablePath: browserPath });
  try {
    const pages = [];
    for (const { id } of surfaces) {
      for (const locale of work.locales) {
        for (const width of work.widths) pages.push(await measureView(browser, base, work, id, locale, width));
      }
    }
    return { digest, chromium: browser.version(), axe: AXE_VERSION, pages };
  } finally {
    await browser.close();
  }
}

/** Does one leased job and returns the result the server checks and stores. */
export async function doAppWork(work, tools) {
  if (work.kind === "hook_build") return buildHook(work.request.source);
  if (work.kind === "interface_review") return measureViews(work, tools);
  throw new Error(`unknown App Studio work ${work.kind}`);
}
