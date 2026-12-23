/** Quality runner for Glass experiences and App Studio builds: takes queued work, builds it without network, opens the exact digest in Chromium and sends a signed measurement. Started by scripts/glass_qa_runner.py or, inside its image, by verifier.mjs. */
import { createHmac } from "node:crypto";
import fs from "node:fs";
import { builderAnswers } from "../locked/container.mjs";
import { doAppWork } from "./app_work.mjs";
import { buildExperience, sha256 } from "./container.mjs";
import { accessibility, AXE_VERSION, embed, measureLayout, walkWithKeyboard } from "./qa_page.mjs";

const RUNNER = "glass-qa-runner/1";
const HEIGHTS = { desktop: 800, tablet: 1024, mobile: 812 };
const MAX_HEIGHT = 8000;

const base = process.env.GLASS_QA_BASE.replace(/\/$/, "");
const key = process.env.GLASS_QA_SIGNING_KEY;
const onlyTenant = process.env.GLASS_QA_TENANT || undefined;
const watchSeconds = Number(process.env.GLASS_QA_WATCH_SECONDS || 0);
const runnerId = process.env.GLASS_QA_RUNNER_ID || "glass-qa-runner";
/** The container health check reads the age of this file: it is written after every claim the server accepted. */
const heartbeat = process.env.GLASS_QA_HEARTBEAT || undefined;
const browserPath = process.env.GLASS_QA_BROWSER || undefined;
const { chromium } = await import(process.env.BROWSER_MODULE);

const say = (event) => console.log(JSON.stringify(event));

/** Sends one signed request. The signature covers time, shop, path and body. */
async function send(route, shop, body) {
  const raw = JSON.stringify(body);
  const time = Math.floor(Date.now() / 1000);
  const mac = createHmac("sha256", key).update(`${time}.${shop}.${route}.${sha256(raw)}`).digest("hex");
  const response = await fetch(base + route, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-glass-runner-signature": `t=${time},v1=${mac}`,
      ...(shop ? { "x-tenant": shop } : {}),
    },
    body: raw,
  });
  const text = await response.text();
  if (!response.ok) throw Object.assign(new Error(`${route} answered ${response.status}: ${text.slice(0, 400)}`), { status: response.status });
  return JSON.parse(text);
}

const sorted = (value) => {
  if (Array.isArray(value)) return value.map(sorted);
  if (!value || typeof value !== "object") return value;
  return Object.fromEntries(Object.keys(value).sort().map((name) => [name, sorted(value[name])]));
};

/** The digest the files themselves yield; the runner measures nothing it cannot identify. */
function digestOf(tenant, artifact) {
  const { projectLockDigest, modelLockDigest, contractDigest, sdkVersion, surface, directionId } = artifact;
  return sha256(JSON.stringify(sorted({
    tenant, projectLockDigest, modelLockDigest, contractDigest, sdkVersion, surface, directionId,
    sourcesSha: sha256(JSON.stringify(sorted(artifact.sourceFiles))),
    sbomSha: artifact.sbomSha256,
  })));
}

function checkIdentity({ tenant, artifact }) {
  const digest = digestOf(tenant, artifact);
  if (digest !== artifact.digest) throw new Error(`the files yield digest ${digest}, not ${artifact.digest}`);
}

/** Opens the experience at one size, as a buyer sees it and once more as the merchant preview shows it. */
async function measureViewport(browser, work, operations, { name, width }) {
  const context = await browser.newContext({ viewport: { width, height: HEIGHTS[name] }, deviceScaleFactor: 1, reducedMotion: "reduce" });
  try {
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(String(error.message ?? error)));
    let refused;
    page.on("requestfailed", (request) => {
      if (request.url().includes(work.artifact.digest)) refused = request.failure()?.errorText;
    });
    // The host page comes from the server itself. Chromium lets no page of unknown origin open a frame on a private address.
    const open = async () => {
      await page.goto(`${base}/health`);
      await page.evaluate(embed, work.frameUrl);
    };
    const served = page.waitForResponse((response) => response.url().includes(work.artifact.digest), { timeout: 30_000 });
    served.catch(() => {}); // Reported below, with the browser's own reason when there is one.
    await open();
    if (refused) throw new Error(`the browser did not open the experience: ${refused}`);
    const response = await served;
    if (!response.ok()) throw new Error(`the experience answered ${response.status()}`);
    const servedSha256 = sha256(await response.body());
    const frame = page.frames().find((candidate) => candidate !== page.mainFrame());
    await frame.waitForLoadState("load");
    const origin = await frame.evaluate(() => globalThis.origin);

    const layout = await frame.evaluate(measureLayout);
    const violations = await accessibility(frame);
    const dockVisible = await frame.evaluate(() => {
      const dock = document.querySelector("[data-studio-prompt]");
      return Boolean(dock && dock.getBoundingClientRect().height > 0);
    });
    const walk = await walkWithKeyboard(page, frame, operations);

    await page.evaluate(() => document.getElementById("experience").contentWindow.postMessage({ type: "veyndo.studio.host", mode: "merchant" }, "*"));
    await frame.waitForTimeout(100);
    const merchantViolations = await accessibility(frame);
    const merchantLayout = await frame.evaluate(measureLayout);

    // The picture shows the buyer's page from top to bottom.
    await open();
    await page.evaluate((height) => {
      document.getElementById("experience").style.height = `${height}px`;
    }, Math.min(Math.max(layout.height, HEIGHTS[name]), MAX_HEIGHT));
    const png = await page.screenshot({ fullPage: true, animations: "disabled" });

    const findings = [
      ...errors.map((error) => `script error: ${error}`),
      ...walk.findings,
      ...(origin === "null" ? [] : [`the experience runs with the origin ${origin}`]),
      ...(dockVisible ? ["the design dock is visible to buyers"] : []),
      ...(layout.headings === 1 ? [] : [`the page shows ${layout.headings} main headings instead of one`]),
    ].map((finding) => `${name}: ${finding}`);
    return {
      name, width, png, servedSha256, findings, walk,
      overflow: [...new Set([...layout.overflow, ...layout.outside, ...merchantLayout.overflow])],
      overlapping: layout.overlapping,
      violations: [...violations, ...merchantViolations.map((violation) => ({ ...violation, merchantPreview: true }))],
    };
  } finally {
    await context.close();
  }
}

/** Turns three measured sizes into the report the server checks and stores. */
function report(work, measured, browserVersion) {
  const tasks = measured.flatMap(({ findings, walk }) => [
    walk.left,
    !findings.some((finding) => finding.includes("main headings")),
    ...walk.operations.map((operation) => operation.byKeyboard),
  ]);
  const checks = [
    ...tasks,
    ...measured.flatMap(({ overflow, overlapping, violations, walk }) => [
      !overflow.length, !overlapping.length, !violations.length, !walk.findings.length,
    ]),
  ];
  const problems = measured.flatMap(({ name, overflow, overlapping, violations }) => [
    ...overflow.map((what) => `${name}: ${what} does not fit`),
    ...overlapping.map((what) => `${name}: ${what} overlap`),
    ...violations.map(({ id, targets }) => `${name}: axe ${id} at ${targets.join(", ")}`),
  ]);
  const served = [...new Set(measured.map(({ servedSha256 }) => servedSha256))];
  return {
    lease: work.lease,
    runnerId,
    result: {
      artifactDigest: work.artifact.digest,
      buildPassed: true,
      typescriptPassed: true,
      viewports: measured.map(({ name, width, png, overflow, overlapping }) => ({
        viewport: name, widthPx: width, screenshotSha256: sha256(png),
        overflowDetected: overflow.length > 0, overlapDetected: overlapping.length > 0,
      })),
      tasksPassed: tasks.filter(Boolean).length,
      tasksTotal: tasks.length,
      axeViolations: measured.reduce((sum, { violations }) => sum + violations.length, 0),
      keyboardNavPassed: measured.every(({ walk }) => walk.findings.length === 0),
      independentVisualReviewer: `automated: ${RUNNER}, Chromium ${browserVersion}, axe-core ${AXE_VERSION}`,
      visualScoreBps: Math.round((checks.filter(Boolean).length / checks.length) * 10_000),
      findings: [...measured.flatMap(({ findings }) => findings), ...problems],
    },
    evidence: {
      servedSha256: served.length === 1 ? served[0] : served.join(","),
      operations: measured[0].walk.operations.map(({ operation }) => {
        const everywhere = measured.map(({ walk }) => walk.operations.find((candidate) => candidate.operation === operation));
        return {
          operation,
          byKeyboard: everywhere.every((found) => found.byKeyboard),
          available: everywhere.every((found) => found.available),
        };
      }),
      details: {
        runner: RUNNER, chromium: browserVersion, axe: AXE_VERSION, receipts: "sample",
        focusOrder: Object.fromEntries(measured.map(({ name, walk }) => [name, walk.order])),
        violations: measured.flatMap(({ name, violations }) => violations.map((violation) => ({ viewport: name, ...violation }))),
      },
    },
    screenshots: measured.map(({ name, png }) => ({ viewport: name, png: png.toString("base64") })),
  };
}

async function measure(work) {
  const operations = JSON.parse(work.artifact.sourceFiles["src/operations.json"]).map(({ operation }) => operation);
  const browser = await chromium.launch({ executablePath: browserPath });
  try {
    const measured = [];
    for (const viewport of work.viewports) measured.push(await measureViewport(browser, work, operations, viewport));
    return report(work, measured, browser.version());
  } finally {
    await browser.close();
  }
}

/** Takes one run from its queued step to the stored audit. */
async function handle(work) {
  let current = work;
  checkIdentity(current);
  if (current.step === "awaiting_build") {
    const { script: _script, htmlSha256: _hash, kind: _kind, ...build } = await buildExperience(current.artifact.sourceFiles);
    const answer = await send(`/api/glass/quality/runs/${current.runId}/build`, current.tenant, { lease: current.lease, build });
    say({ event: "built", tenant: current.tenant, runId: current.runId, digest: answer.work?.artifact.digest ?? null, reason: answer.reason ?? null, durationMs: build.durationMs });
    if (!answer.work) return;
    current = answer.work;
    checkIdentity(current);
  }
  const answer = await send(`/api/glass/quality/runs/${current.runId}/measurement`, current.tenant, await measure(current));
  say({ event: "measured", tenant: current.tenant, runId: current.runId, digest: answer.artifactDigest, passed: answer.passed, auditId: answer.auditId, findings: answer.findings });
}

/**
 * Tells the server that this runner still works on a job until the returned function is called. The first report comes
 * before the work: a build in a local container stops everything else here, for less time than one report holds the job.
 */
async function reportAlive(work) {
  const renew = () => send(`/api/developer/runner/${work.id}/renew`, work.tenant, { lease: work.lease, runnerId });
  try {
    const { leaseSeconds } = await renew();
    // A report that fails is followed by others in time; the result is refused if the job is gone by then.
    const timer = setInterval(() => renew().catch(() => {}), (leaseSeconds * 1000) / 4);
    return () => clearInterval(timer);
  } catch (error) {
    // Without a report the job stays here for its whole first lease. A server that does not know the call refuses it with
    // 403, as it does every address without a registered permission; a wrong key would be 401.
    if (error.status !== 403) say({ event: "waiting", runId: work.id, error: String(error.message ?? error).slice(0, 400) });
    return () => {};
  }
}

/** Takes one job of App Studio from its lease to the stored result. */
async function handleApp(work) {
  const done = await reportAlive(work);
  // What cannot be done here is told at once, so nobody waits for a lease to run out.
  const outcome = await doAppWork(work, { base, chromium, browserPath }).then(
    (result) => ({ result }),
    (error) => ({ failure: String(error.message ?? error) }),
  );
  done();
  const answer = await send(`/api/developer/runner/${work.id}/result`, work.tenant, { lease: work.lease, runnerId, ...outcome });
  say({ event: work.kind, tenant: work.tenant, runId: work.id, state: answer.state, reason: answer.reason ?? null });
}

/** The next work and who does it: experiences first, then App Studio. */
async function next() {
  const claim = { runnerId, ...(onlyTenant ? { tenant: onlyTenant } : {}) };
  const { work: glass } = await send("/api/glass/quality/claim", "", claim);
  const { work } = glass ? { work: null } : await send("/api/developer/runner/claim", "", claim);
  if (heartbeat) fs.writeFileSync(heartbeat, new Date().toISOString());
  if (glass) return { work: glass, id: glass.runId, run: handle };
  return work && { work, id: work.id, run: handleApp };
}

/** Asks for work when a build could start. A server that is restarting is asked again; a server that refuses the key is not. */
async function asked() {
  // Taken work nobody can build would look measured-in-progress for a whole lease and hide the stopped builder.
  if (!(await builderAnswers())) {
    say({ event: "waiting", error: "the page builder does not answer" });
    return null;
  }
  try {
    return await next();
  } catch (error) {
    if ([401, 403].includes(error.status)) throw new Error(`the server refuses GLASS_QA_SIGNING_KEY; both sides need the same key (${error.message})`);
    if (!watchSeconds) throw error;
    say({ event: "waiting", error: String(error.cause?.code ?? error.message).slice(0, 400) });
    return null;
  }
}

let failures = 0;
for (;;) {
  const found = await asked();
  if (found) {
    try {
      await found.run(found.work);
    } catch (error) {
      // The lease runs out and another attempt follows; the server gives up after a few.
      failures += 1;
      say({ event: "failed", tenant: found.work.tenant, runId: found.id, error: String(error.message ?? error) });
      if (!watchSeconds) break;
    }
  } else if (watchSeconds) {
    await new Promise((resolve) => setTimeout(resolve, watchSeconds * 1000));
  } else {
    break;
  }
}
process.exitCode = failures ? 1 : 0;
