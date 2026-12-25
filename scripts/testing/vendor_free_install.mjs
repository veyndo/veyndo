/** The first work of a self-hosted merchant by hand in Chromium; started by scripts/testing/vendor_free_install.py. The browser may open no address but the installation's own. */
import assert from "node:assert/strict";
import { randomBytes, randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const { base, mailbox, app, screens } = JSON.parse(
  readFileSync(process.env.VENDOR_FREE_FIXTURE, "utf8"),
);
const suffix = randomUUID().slice(0, 8);
const shop = {
  id: `browser-${suffix}`,
  email: `browser-${suffix}@example.test`,
  password: `Synthetic-owner-${randomUUID()}`,
};
const model = "tool-rental";
const pool = "tools";
const foreign = new Set();
const errors = [];
// Names are not looked up at all: whatever is not on this machine cannot be reached by accident.
const browser = await chromium.launch({
  args: ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"],
});

async function person() {
  const context = await browser.newContext({
    locale: "de-DE",
    timezoneId: "Europe/Berlin",
  });
  const page = await context.newPage();
  page.setDefaultTimeout(30000);
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (/^(https?|wss?):$/.test(url.protocol) && url.host !== new URL(base).host)
      foreign.add(url.origin);
  });
  page.on("pageerror", (error) => errors.push(String(error)));
  return page;
}

const merchant = await person();
const shopper = await person();
let token = "";

/** The merchant's own API access, for reading what the browser did and for the settings Studio has no screen for. */
async function api(route, body, method = body ? "POST" : "GET") {
  const response = await fetch(base + route, {
    method,
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${token}`,
      "x-tenant": shop.id,
    },
    body: body && JSON.stringify(body),
  });
  const answer = await response.json();
  assert.equal(response.status, 200, `${route}: ${JSON.stringify(answer)}`);
  return answer;
}

async function login() {
  const response = await fetch(`${base}/api/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ email: shop.email, password: shop.password }),
  });
  assert.equal(response.status, 200);
  token = (await response.json()).token;
}

async function step(name, work) {
  const started = Date.now();
  try {
    await work();
    console.log(
      `PASS Chromium ${name} (${((Date.now() - started) / 1000).toFixed(0)}s)`,
    );
  } catch (error) {
    for (const [who, page] of [
      ["merchant", merchant],
      ["shopper", shopper],
    ])
      await page
        .screenshot({ path: path.join(screens, `${who}.png`), fullPage: true })
        .catch(() => {});
    console.error(`FAIL Chromium ${name}; screenshots in ${screens}`);
    throw error;
  }
}

/** Closes a passing notice once it appears; a page without one stays as it is. */
async function declineOptionalTracking(page) {
  const banner = page.getByRole("dialog", { name: "Datenschutzauswahl" });
  const decline = banner.getByRole("button", { name: "Optionales ablehnen" });
  if (await decline.click({ timeout: 10000 }).then(() => true, () => false))
    await banner.waitFor({ state: "hidden" });
}

const openArea = (area) =>
  merchant.goto(`${base}/?shop=${shop.id}&studio=${area}#merchant`);

await step("creates a shop in Studio", async () => {
  await merchant.goto(`${base}/#merchant`);
  await merchant
    .locator(".account-tabs")
    .getByRole("button")
    .nth(1)
    .click();
  const form = merchant.locator("form.account-form");
  for (const [name, value] of [
    ["email", shop.email],
    ["name", "Browser Owner"],
    ["password", shop.password],
    ["workspaceName", "Browser Rental"],
    ["workspaceId", shop.id],
  ])
    await form.locator(`input[name=${name}]`).fill(value);
  await form.locator("button[type=submit]").click();
  await merchant.getByRole("button", { name: "Abmelden" }).waitFor();
  await login();
});

await step("publishes a rental offer in Studio", async () => {
  await openArea("modularCommerce&view=reservations");
  await merchant.getByRole("button", { name: "Neues anlegen" }).click();
  const resource = merchant.getByRole("dialog", { name: "Neues anlegen" });
  await resource.getByLabel(/^Gegenstand oder Raum/).fill(pool);
  await resource.getByLabel(/^Wie viele gleichzeitig/).fill("2");
  await resource.getByRole("button", { name: "Bestätigen" }).click();
  await resource.waitFor({ state: "hidden" });
  await openArea("modularCommerce");
  const composer = merchant.getByRole("region", {
    name: "Geschäftsmodelle kombinieren",
  });
  const offer = /^Miete & Überlassung/;
  await composer.getByRole("checkbox", { name: offer }).check();
  const part = (group) =>
    composer.getByRole("group", { name: group }).getByLabel(offer);
  await part(/^Produkt, das den Preis bestimmt/).fill("bag");
  await part("Kapazitätspool").fill(pool);
  await composer.getByLabel("Modell-ID").fill(model);
  await composer.getByRole("button", { name: "Erstellen und prüfen" }).click();
  await composer
    .getByRole("button", { name: "Gemeinsames Angebot veröffentlichen" })
    .click();
  await merchant.getByText(new RegExp(`^${model} · [0-9a-f]{12}$`)).waitFor();
  // Every customer may pay on invoice; the first-run setup of Studio offers the same switch.
  const settings = await api("/api/merchant/commerce");
  settings.data.payments.find((m) => m.id === "invoice").businessOnly = false;
  await api(
    "/api/merchant/commerce",
    { data: settings.data, revision: settings.revision },
    "PUT",
  );
});

await step("orders the rental on invoice in the storefront", async () => {
  await shopper.goto(`${base}/?shop=${shop.id}#commerce-flow/${model}`);
  await declineOptionalTracking(shopper);
  const slot = shopper.locator("section.modular-custom-slot");
  const inputs = slot.locator("input[type=datetime-local]");
  await inputs.nth(0).fill("2027-03-01T09:00");
  await inputs.nth(1).fill("2027-03-02T09:00");
  await slot.getByRole("button").click();
  await shopper.getByText(/ist für dich reserviert/).waitFor();
  await shopper
    .getByRole("button", { name: "In den Warenkorb" })
    .first()
    .click();
  const checkout = shopper.getByRole("dialog", { name: "Zur Kasse" });
  await checkout.waitFor();
  for (const [label, value] of [
    ["E-Mail", `renter-${suffix}@example.test`],
    ["Vorname", "Rita"],
    ["Nachname", "Rental"],
    ["Straße und Hausnummer", "Hauptstraße 1"],
    ["Postleitzahl", "10115"],
    ["Ort", "Berlin"],
  ])
    await checkout.getByRole("textbox", { name: label }).fill(value);
  await checkout.getByRole("radio", { name: /Rechnung/ }).check();
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen/ })
    .click();
  await shopper
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const { elements } = await api("/api/merchant/orders");
  assert.equal(elements.length, 1, JSON.stringify(elements));
  const order = await api(`/api/merchant/orders/${elements[0].id}`);
  assert.match(JSON.stringify(order), /"invoice"/);
  const { allocations } = await api(
    `/api/merchant/commerce/capacity/${pool}`,
  );
  assert.equal(allocations.length, 1);
});

await step("stores an app secret in Studio", async () => {
  await api("/api/apps", app);
  await openArea("apps");
  const secret = randomBytes(32).toString("hex");
  await merchant
    .getByRole("button", { name: /Erweiterungsbeispiel.*App verwalten/ })
    .click();
  await merchant.getByLabel("Neuer Schlüssel (32–4096 Zeichen)").fill(secret);
  const approve = { name: "Freigeben & rotieren" };
  await merchant.getByRole("button", approve).click();
  await merchant
    .getByRole("dialog", approve)
    .getByRole("button", approve)
    .click();
  await merchant.getByText("Schlüssel rotiert").waitFor();
  const stored = await api(`/api/apps/${app.manifest.id}/secrets`);
  assert.equal(stored.secrets[0].revision, 1);
  assert.ok(!JSON.stringify(stored).includes(secret));
});

await step("recovers a password with a mailed link", async () => {
  const signOut = merchant.getByRole("button", { name: "Abmelden" });
  await signOut.click();
  await signOut.waitFor({ state: "hidden" });
  const link = merchant.getByRole("link", { name: "Passwort vergessen?" });
  assert.equal(await link.getAttribute("href"), "/#recover");
  const [recovery] = await Promise.all([
    merchant.context().waitForEvent("page"),
    link.click(),
  ]);
  await recovery.getByRole("textbox", { name: "E-Mail" }).fill(shop.email);
  await recovery.getByRole("button", { name: "Link senden" }).click();
  await recovery.getByText(/ist ein Link unterwegs/).waitFor();
  let links = [];
  for (let attempt = 0; attempt < 120 && !links.length; attempt++) {
    links = await (
      await fetch(`${mailbox}/${encodeURIComponent(shop.email)}`)
    ).json();
    if (!links.length) await recovery.waitForTimeout(250);
  }
  assert.equal(links.length, 1, "One mail with one link");
  assert.ok(links[0].startsWith(`${base}/#recover/`), "The link opens here");
  // The link opens in the tab that asked for it, where only the fragment changes.
  await recovery.goto(links[0]);
  shop.password = `Recovered-owner-${randomUUID()}`;
  await recovery.getByLabel("Neues Passwort").fill(shop.password);
  assert.ok(
    !recovery.url().includes(links[0].split("/").at(-1)),
    "The address no longer holds the link's token",
  );
  await recovery.getByRole("button", { name: "Passwort speichern" }).click();
  await recovery.getByText(/Dein Passwort ist geändert/).waitFor();
  await recovery.close();
  await merchant.reload();
  await merchant.getByRole("textbox", { name: "E-Mail" }).fill(shop.email);
  await merchant
    .getByRole("textbox", { name: /^Passwort/ })
    .fill(shop.password);
  await merchant
    .getByRole("button", { name: "Anmelden", exact: true })
    .last()
    .click();
  await merchant.getByRole("button", { name: "Abmelden" }).waitFor();
  await login();
});

await step("publishes a generated page in Studio", async () => {
  // The price a page quotes and the permission to request a quote have an API and no Studio screen yet.
  await api("/api/merchant/commerce/eis/setup", {
    principals: [
      { id: "@self", partyRef: "@self", displayKind: "operator", active: true },
    ],
    mandates: [
      {
        id: "page-builder",
        principalId: "@self",
        role: "merchant",
        active: true,
        allowedActions: ["discover_offers", "request_quote", "commit_agreement"],
      },
    ],
    offers: [
      {
        id: `offer:${model}-day`,
        modelLockId: `${model}@1.0.0`,
        offerVersion: 1,
        active: true,
        parameters: { unitMinor: 10000, taxBps: 1900, currency: "EUR" },
      },
    ],
  });
  await openArea("modularCommerce");
  const shell = merchant.getByTestId("trusted-host-shell");
  await shell.getByLabel("ID des Geschäftsmodells").fill(`${model}@1.0.0`);
  await shell.getByLabel("Angezeigt in").selectOption({ label: "Shop" });
  const promote = shell.getByTestId("trusted-promote-btn");
  assert.ok(await promote.isDisabled(), "Nothing to publish yet");
  await shell.getByRole("button", { name: "Seite bauen" }).click();
  await shell.getByTestId("glass-quality-status").waitFor();
  assert.ok(await promote.isDisabled(), "An unmeasured page cannot go live");
  await shell
    .getByText(/Genau diese Version hat die Qualitätsprüfung bestanden/)
    .waitFor({ timeout: 180000 });
  await promote.click();
  await shell.getByText(/^Version online: [0-9a-f]{64}$/).waitFor();
  await shopper.goto("about:blank");
  await shopper.goto(`${base}/?shop=${shop.id}#commerce-flow/${model}`);
  const frame = shopper
    .getByTestId("isolated-glass-iframe")
    .contentFrame();
  await frame.getByRole("button").first().waitFor();
  await frame.locator("[data-region=brandHero]").waitFor();
});

await browser.close();
assert.deepEqual([...foreign], [], "The browser opened another address");
assert.deepEqual(errors, [], "The pages reported script errors");
console.log(
  "PASS Chromium opened no address but the installation's own and saw no script error",
);
