/** Build actual guest bundles, promote through operator CAS, execute a real agreement and re-read it after refresh. */
import assert from "node:assert/strict";
import { randomUUID, createHash } from "node:crypto";
import { test } from "node:test";
import axe from "axe-core";
import { chromium } from "playwright";
import { buildExperience } from "../../scripts/experience.mjs";

const model = "training";
const brand = "Field Studies";
const base = process.env.EXPERIENCE_TEST_URL;
const layouts = ["editorial", "utilitarian", "expressive"];
const sample = {
  surface: {
    profileId: model,
    profileVersion: "1.0.0",
    channel: "storefront",
    missingBindings: [],
    tasks: [
      {
        id: "field.sample",
        goalKey: "title",
        instanceId: "sensor:a",
        initialState: "initial",
        pattern: "measurement",
        locales: {
          en: { title: "Take sample", enter: "Record", reading: "Reading" },
        },
        actions: [
          {
            id: "enter",
            operation: "sample.take",
            fromStates: ["initial"],
            toState: "done",
            requiresApproval: false,
            labelKey: "enter",
            contract: {
              name: "sample.take",
              inputSchema: {
                type: "object",
                properties: { reading: { type: "integer" } },
                required: ["reading"],
              },
            },
          },
        ],
      },
    ],
  },
  directions: layouts.map((id) => ({ id, tokens: { brandName: brand } })),
};
const hash = (s) => createHash("sha256").update(s).digest("hex");

test("generated_code_no_raw_db", async () => {
  for (const bad of [
    'import pg from "pg";',
    'import x from "../hidden";',
    'import("https://example.test")',
    'fetch("/db")',
    'indexedDB.open("shop")',
  ]) {
    await assert.rejects(
      buildExperience(sample, layouts[0], bad),
      /Unapproved/,
    );
  }
  await assert.rejects(
    buildExperience(
      {
        ...sample,
        surface: { ...sample.surface, missingBindings: ["missing"] },
      },
      layouts[0],
    ),
    /Incomplete/,
  );
});

test("manual_source_survives_model_and_instance_upgrade", async () => {
  const artifact = await buildExperience(sample, layouts[0]);
  const edited = artifact.source.replace(
    "<header>",
    '<header data-hand-crafted="true">',
  );
  const upgraded = structuredClone(sample);
  upgraded.surface.profileVersion = "1.1.0";
  upgraded.surface.tasks[0].instanceId = "other";
  const rebuilt = await buildExperience(upgraded, layouts[1], edited);
  assert.equal(edited, rebuilt.source);
  assert.notEqual(
    rebuilt.manifest.artifactDigest,
    artifact.manifest.artifactDigest,
  );
  assert.equal(rebuilt.manifest.bindings[0].instanceId, "other");
  assert.equal(rebuilt.manifest.sourceDigest, hash(edited));
  assert.equal(rebuilt.manifest.artifactDigest, hash(rebuilt.html));
});

test("new_module_ui_without_registry_edit", async () => {
  const { JSDOM } = await import("jsdom");
  const data = structuredClone(sample);
  for (const direction of data.directions)
    direction.tokens.brandName = "</script><img src=x>";
  for (const id of layouts) {
    const artifact = await buildExperience(data, id);
    const dom = new JSDOM(artifact.html, {
      runScripts: "dangerously",
      url: "https://preview.invalid/",
    });
    const { window } = dom;
    try {
      await new Promise((resolve) => setTimeout(resolve, 80));
      assert.equal(
        window.document.querySelector("h1").textContent,
        data.directions[0].tokens.brandName,
      );
      assert.equal(window.document.querySelector("img"), null);
      assert.equal(
        window.document.querySelector('input[name="reading"]').type,
        "number",
      );
      assert.equal(
        window.document.querySelector("button").textContent,
        "Record",
      );
      window.eval(axe.source);
      const audit = await window.axe.run(window.document, {
        rules: { "color-contrast": { enabled: false } },
      });
      assert.deepEqual(
        Array.from(audit.violations, (v) => v.id),
        [],
        id,
      );
    } finally {
      window.close();
    }
  }
});

async function seed() {
  const url = new URL(base);
  assert.ok(
    url.protocol === "http:" &&
      ["localhost", "127.0.0.1"].includes(url.hostname),
    "local test server only",
  );
  const shop = "ui-" + randomUUID().slice(0, 8);
  const headers = { "Content-Type": "application/json" };
  async function request(path, body) {
    const res = await fetch(url.origin + path, {
      method: body ? "POST" : "GET",
      headers,
      body: JSON.stringify(body),
      redirect: "error",
    });
    const text = await res.text();
    assert.ok(res.ok, JSON.stringify([path, res.status, text]).slice(0, 400));
    return JSON.parse(text);
  }
  const user = await request("/api/auth/register", {
    workspaceId: shop,
    workspaceName: "UI laboratory",
    name: "Operator",
    email: shop + "@example.test",
    password: "Fixture-" + randomUUID() + "!",
  });
  headers["x-tenant"] = user.workspace;
  headers.Authorization = "Bearer " + user.token;
  const post = (path, body) => request("/api/merchant/commerce/" + path, body);
  const graph = await post("models/compile", {
    rootId: model,
    definitions: [
      {
        id: model,
        version: "1.0.0",
        entries: [
          {
            kind: "capability",
            entryId: "pass",
            capability: "orders.fulfilment",
            version: "^1.0.0",
          },
        ],
        exports: ["pass"],
      },
    ],
  });
  await post("offers/publish", {
    offerId: "studio-pass",
    offerVersion: 1,
    modelId: model,
    modelVersion: "1.0.0",
    compiledDigest: graph.digest,
    currency: "EUR",
    ttlSeconds: 900,
    lines: [
      {
        entry: "pass",
        subject: {
          tenant: user.workspace,
          source: "app:workshop",
          resourceType: "access",
          id: "annual-pass",
          version: "1",
        },
        commitment: { kind: "grant_access" },
        charge: { kind: "recurring", period: "year", timing: "advance" },
        grossMinor: 119,
        taxRateBasisPoints: 1900,
      },
    ],
  });
  const plan = await post("design/plan", {
    profileId: model,
    brandName: brand,
  });
  const page =
    url.origin + "/?shop=" + user.workspace + "#commerce-flow/" + model;
  async function release(id) {
    const artifact = await buildExperience(plan, id);
    const preview = await post("design/preview", artifact);
    assert.equal(preview.artifactDigest, artifact.manifest.artifactDigest);
    const approval = await post("design/approve", preview);
    const live = await post("design/publish", approval);
    const response = await fetch(url.origin + live.url);
    assert.equal(hash(await response.text()), preview.artifactDigest);
    assert.match(
      response.headers.get("content-security-policy"),
      /sandbox allow-scripts;/,
    );
    return artifact;
  }
  async function embed() {
    const res = await fetch(
      url.origin + "/store-api/commerce/tasks/" + model + "?channel=embed",
      { headers: { "x-tenant": user.workspace } },
    );
    assert.ok(res.ok);
    const bundle = await res.json();
    assert.equal(bundle.surface.channel, "embed");
    assert.ok(bundle.embedTag.includes('tenant="' + user.workspace + '"'));
    return bundle;
  }
  return { page, release, post, embed };
}

if (process.argv.includes("--seed")) {
  test("release all directions on the disposable local server", async () => {
    const { page, release } = await seed();
    console.log(page);
    for (const layout of layouts) await release(layout);
  });
} else {
  test(
    "three_distinct_rendered_designs_same_bindings, iframe_cannot_access_parent_secret, native_receipt_verified_after_browser_reload",
    { skip: !base },
    async () => {
      const fixture = await seed();
      const browser = await chromium.launch();
      try {
        const page = await browser.newPage({ locale: "en-US" });
        const images = new Set();
        let actions;
        for (const id of layouts) {
          const { manifest } = await fixture.release(id);
          actions ??= manifest.bindings;
          assert.deepEqual(manifest.bindings, actions);
          if (id === layouts[0]) {
            await page.goto(fixture.page);
            await page.getByRole("button", { name: "Reject optional" }).click();
          } else {
            await page.reload();
          }
          const app = page.frameLocator('iframe[title="training"]');
          await app.getByRole("heading", { name: brand }).waitFor();
          await app.getByRole("heading", { name: "studio-pass" }).waitFor();
          const frame = page
            .frames()
            .find((f) => f.url().includes("/commerce/experience/"));
          assert.ok(frame);
          await page.evaluate(() =>
            localStorage.setItem("private", "parent-only"),
          );
          assert.equal(
            await frame.evaluate(() => {
              try {
                return parent.localStorage.private;
              } catch (e) {
                return e.name;
              }
            }),
            "SecurityError",
          );
          assert.equal(
            await frame.evaluate(async () => {
              try {
                await fetch("/health");
                return false;
              } catch {
                return true;
              }
            }),
            true,
          );
          await frame.addScriptTag({
            path: "node_modules/axe-core/axe.min.js",
          });
          for (const width of [320, 375, 768, 1024, 1440]) {
            await page.setViewportSize({ width, height: 860 });
            assert.equal(
              await frame.evaluate(
                () => document.documentElement.scrollWidth > innerWidth,
              ),
              false,
            );
            const issues = await frame.evaluate(async () =>
              (await window.axe.run(document)).violations.map((v) => v.id),
            );
            assert.deepEqual(issues, []);
          }
          images.add(hash(await app.locator("main").screenshot()));
        }
        assert.equal(images.size, 3);
        await page
          .frameLocator('iframe[title="training"]')
          .getByRole("article")
          .filter({ hasText: "studio-pass" })
          .getByRole("button")
          .click();
        await page.waitForFunction(
          () =>
            document.activeElement?.textContent?.includes("studio-pass") &&
            document.activeElement.tagName === "BUTTON",
        );
        await page.keyboard.press("Enter");
        await verifyAgreement(page, fixture, actions, "storefront");
        const bundle = await fixture.embed();
        const embedded = await browser.newPage({ locale: "en-US" });
        await embedded.route("**/integration.html", (route) =>
          route.fulfill({
            contentType: "text/html",
            body: `<!doctype html><html lang="en"><title>Embedded shop</title><body>${bundle.embedTag}<script type="module" src="/assets/elements.js"></script></body></html>`,
          }),
        );
        await embedded.goto(new URL("/integration.html", fixture.page).href);
        const bindings = bundle.surface.tasks.flatMap((t) =>
          t.actions.map((a) => ({
            taskId: t.id,
            actionId: a.id,
            operation: a.operation,
          })),
        );
        await embedded
          .getByRole("button", { name: /Request quote.*studio-pass/ })
          .click();
        await verifyAgreement(embedded, fixture, bindings, "embed");
      } finally {
        await browser.close();
      }
    },
  );
}

async function verifyAgreement(page, fixture, actions, channel) {
  const responseFor = (operation) => {
    const binding = actions.find((a) => a.operation === operation);
    assert.ok(binding);
    return page.waitForResponse((response) => {
      if (!response.url().endsWith("/tasks/invoke")) return false;
      const body = response.request().postDataJSON();
      return (
        body.channel === channel &&
        body.taskId === binding.taskId &&
        body.actionId === binding.actionId
      );
    });
  };
  const receiptResponse = responseFor("commerce.quotes.confirm");
  await page.getByRole("button", { name: "Accept these terms" }).click();
  const { data: receipt } = await (await receiptResponse).json();
  assert.ok(receipt.agreementId);
  assert.equal(receipt.terms.dueNowMinor, 119);
  await page.getByText(receipt.agreementId, { exact: false }).waitFor();
  const replay = responseFor("commerce.quotes.receipt");
  await page.reload();
  assert.deepEqual((await (await replay).json()).data, receipt);
  await page.getByText(receipt.agreementId, { exact: false }).waitFor();
  const native = await fixture.post(
    "agreements/" + encodeURIComponent(receipt.agreementId),
  );
  assert.deepEqual(native.acceptance, receipt);
}
