/** Real-browser journeys through Studio, storefront and operator console; started by scripts/browser_journeys.py with disposable shops or, read-mostly, against a deployed environment. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const { base, shops, mode, database } = JSON.parse(
  readFileSync(process.env.JOURNEY_FIXTURE, "utf8"),
);
const deployed = mode === "deployed";
if (deployed)
  assert.match(base, /^https:\/\/|^http:\/\/(127\.0\.0\.1|localhost)[:/]/);
else
  assert.match(base, /^http:\/\/127\.0\.0\.1:\d+$/, "Journeys run on loopback");
const only = new Set(
  (process.env.JOURNEY_ONLY ?? "").split(",").filter(Boolean),
);
const screens = process.env.JOURNEY_ARTIFACTS ?? "artifacts/browser-journeys";
/** Optional handbook captures: with JOURNEY_CAPTURE=<dir>, named checkpoints save a viewport screenshot there. */
const captures = process.env.JOURNEY_CAPTURE;
async function capture(page, name) {
  if (!captures) return;
  await page.waitForLoadState("networkidle").catch(() => {});
  await page.screenshot({ path: path.join(captures, `${name}.png`) });
}
mkdirSync(screens, { recursive: true });
const browser = await chromium.launch();
const failures = [];

/** Routes a deployed run must never write to: orders, payments, refunds, POS sales, releases, installs and other writes. */
const DEPLOYED_FORBIDDEN = [
  /^\/store-api\/checkout\/order/,
  /^\/store-api\/payments/,
  /^\/store-api\/b2b\/(quote|approval|list)/,
  /^\/api\/pos\/register\/complete/,
  /^\/api\/payment-providers/,
  /^\/api\/merchant\/orders/,
  /^\/api\/environments/,
  /^\/api\/releases/,
  /^\/api\/apps/,
  /^\/api\/merchant\/(products|categories|catalog)/,
  /^\/api\/b2b\/(company|unit|member|quote|catalog)/,
  /^\/api\/platform/,
  /refund/,
];

/**
 * In deployed mode the browser may read, keep a guest cart and consent choice and save
 * the actor's own Studio layout; any other merchant PUT/PATCH/DELETE and every
 * forbidden route is aborted and fails the journey.
 */
async function guardDeployed(context, violations) {
  await context.route("**/*", (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const method = request.method();
    const write =
      (["PUT", "PATCH", "DELETE"].includes(method) &&
        url.pathname.startsWith("/api/") &&
        url.pathname !== "/api/studio/workspace") ||
      (method !== "GET" &&
        DEPLOYED_FORBIDDEN.some((pattern) => pattern.test(url.pathname)));
    if (url.origin === new URL(base).origin && write) {
      violations.push(`${method} ${url.pathname}`);
      return route.abort();
    }
    return route.continue();
  });
}

/**
 * One independent journey in its own browser context. A failure keeps a screenshot
 * and the remaining journeys still run. Only journeys marked `deployed` run against
 * a deployed environment; they always run behind the write guard, locally too.
 */
async function journey(name, locale, steps, options = {}) {
  if (only.size && !only.has(name)) return;
  if (deployed && !options.deployed) return;
  const context = await browser.newContext({ locale });
  const violations = [];
  if (options.deployed) await guardDeployed(context, violations);
  const page = await context.newPage();
  page.setDefaultTimeout(20000);
  const started = Date.now();
  try {
    await steps(page);
    assert.deepEqual(violations, [], "A deployed journey attempted a write");
    console.log(
      "PASS journey:",
      name,
      `(${((Date.now() - started) / 1000).toFixed(1)}s)`,
    );
  } catch (error) {
    failures.push(name);
    console.error("FAIL journey:", name, "\n", error);
    if (violations.length)
      console.error("Blocked deployed writes:", violations.join(", "));
    await page
      .screenshot({ path: path.join(screens, `${name}.png`), fullPage: true })
      .catch(() => {});
  } finally {
    await context.close();
  }
}

/** The shop's merchant API, for reading what the browser changed. */
async function api(page, shop, route, init = {}, tenant = shop.id) {
  const response = await page.request.fetch(base + route, {
    ...init,
    headers: {
      Authorization: `Bearer ${shop.token}`,
      "x-tenant": tenant,
      ...init.headers,
    },
  });
  assert.equal(response.status(), 200, `${route}: ${await response.text()}`);
  return response.json();
}

/** The rows a statement reads from this run's PostgreSQL, each a list of texts; `:'shop'` names the shop. */
function stored(shop, statement) {
  const [command, ...options] = database;
  return execFileSync(
    command,
    [
      ...options,
      "-XqAt",
      "-F",
      "\t",
      "-v",
      "ON_ERROR_STOP=1",
      "-v",
      `shop=${shop.id}`,
    ],
    { input: statement, encoding: "utf8" },
  )
    .split("\n")
    .filter(Boolean)
    .map((row) => row.split("\t"));
}

/** Polls `read` until `accept` holds; returns the accepted value. */
async function eventually(page, read, accept, message) {
  let value;
  for (let attempt = 0; attempt < 40; attempt++) {
    value = await read();
    if (accept(value)) return value;
    await page.waitForTimeout(250);
  }
  assert.fail(`${message}: ${JSON.stringify(value)?.slice(0, 800)}`);
}

/** The id of the shop's private sandbox with this name. */
async function sandboxId(page, shop, name) {
  const environments = await api(page, shop, "/api/environments");
  const list =
    environments.elements ?? environments.environments ?? environments;
  const found = list.find((environment) => environment.name === name);
  assert.ok(found, `Sandbox ${name}: ${JSON.stringify(environments)}`);
  return found.id;
}

/** Products whose name or number matches, read through the merchant list API. */
async function findProducts(page, shop, search, tenant = shop.id) {
  const list = await api(
    page,
    shop,
    `/api/merchant/products?search=${encodeURIComponent(search)}`,
    {},
    tenant,
  );
  return list.elements;
}

/** A guest order through the Store API, as another shopper would place it. */
async function storeOrder(page, shop, productId) {
  const store = async (route, data, headers, method = "POST") => {
    const response = await page.request.fetch(base + route, {
      method,
      data,
      headers: { "x-tenant": shop.id, ...headers },
    });
    assert.equal(response.status(), 200, `${route}: ${await response.text()}`);
    return response.json();
  };
  let cart = await store("/store-api/checkout/cart", {
    session: crypto.randomUUID(),
  });
  const headers = { "sw-context-token": cart.token };
  cart = await store(
    "/store-api/checkout/cart/line-item",
    { items: [{ referencedId: productId, quantity: 1 }] },
    headers,
  );
  const checkout = {
    ...cart.checkout,
    paymentMethodId: "demo-card",
    customerEmail: "parallel-buyer@example.test",
    billingAddress: {
      name: "Paul Parallel",
      firstName: "Paul",
      lastName: "Parallel",
      street: "Nebenstraße 3",
      postalCode: "10115",
      city: "Berlin",
      country: "DE",
    },
  };
  await store(
    "/store-api/checkout/context",
    { revision: cart.revision, checkout },
    headers,
    "PUT",
  );
  return store(
    "/store-api/checkout/order",
    {},
    { ...headers, "Idempotency-Key": crypto.randomUUID() },
  );
}

/** Declines optional tracking once the consent banner appears (it may render after the page). */
async function declineOptionalTracking(page) {
  const banner = page.getByRole("dialog", { name: "Datenschutzauswahl" });
  const decline = banner.getByRole("button", { name: "Optionales ablehnen" });
  if (
    await decline.click({ timeout: 10000 }).then(
      () => true,
      () => false,
    )
  )
    await banner.waitFor({ state: "hidden" });
}

async function signIn(page, shop, area = "") {
  await page.goto(`${base}/?shop=${shop.id}#merchant`);
  await page.getByRole("textbox", { name: "E-Mail" }).fill(shop.email);
  await page.getByRole("textbox", { name: /^Passwort/ }).fill(shop.password);
  await page
    .getByRole("button", { name: "Anmelden", exact: true })
    .last()
    .click();
  await page.getByRole("button", { name: "Abmelden" }).waitFor();
  if (area) await openArea(page, shop, area);
}

async function openArea(page, shop, area) {
  await page.goto(`${base}/?shop=${shop.id}&studio=${area}#merchant`);
}

function studioNavigation(page, label) {
  return page
    .getByRole("navigation", { name: "Veyndo Studio" })
    .getByRole("button", { name: label, exact: true });
}

/** Selects the first option whose label starts with `prefix` (labels that carry counts). */
async function selectStartingWith(select, prefix) {
  const value = await select.evaluate(
    (element, start) =>
      [...element.options].find((option) =>
        option.label.trim().startsWith(start),
      )?.value,
    prefix,
  );
  assert.ok(value !== undefined, `No option starting with ${prefix}`);
  await select.selectOption(value);
}

/** Main-language content: journey shops keep English (United Kingdom) as their main language. */
async function mainContentLanguage(page) {
  await page
    .getByRole("combobox", { name: "Inhaltssprache" })
    .first()
    .selectOption({ index: 0 });
}

/** The guest checkout form of the storefront cart dialog. */
async function guestDetails(checkout, email) {
  for (const [label, value] of [
    ["E-Mail", email],
    ["Vorname", "Jana"],
    ["Nachname", "Journey"],
    ["Straße und Hausnummer", "Teststraße 1"],
    ["Postleitzahl", "10115"],
    ["Ort", "Berlin"],
  ])
    await checkout.getByRole("textbox", { name: label }).fill(value);
}

async function openOnlyOrder(page) {
  await page.getByRole("button", { name: "Details öffnen" }).first().click();
  // Order numbers carry the shop's prefix (the first six letters of a journey shop: JOURNE).
  await page.getByRole("heading", { name: /^JOURNE-/ }).waitFor();
}

/** Waits until the company basis holds the journey's address. */
async function expectSaved(page, shop) {
  const saved = await eventually(
    page,
    () => api(page, shop, "/api/settings/master-data"),
    (value) => value.revision > 0,
    "The company details were never saved",
  );
  assert.equal(saved.data.country, "DE");
  assert.equal(saved.data.city, "Musterhausen");
}

/** Fills the first-run company form; the country is chosen by typing its name. */
async function companyDetails(page) {
  const form = page.locator("form.setup-basics");
  for (const [label, value] of [
    ["Name", "Journey Owner"],
    ["E-Mail", "owner@example.test"],
    ["Straße", "Musterweg"],
    ["Hausnummer", "16"],
    ["Postleitzahl", "00123"],
    ["Ort", "Musterhausen"],
  ])
    await form.getByLabel(label, { exact: true }).fill(value);
  return form;
}

/** Marks the open setup area as reviewed and waits for the next one. */
async function reviewed(page, next) {
  await page.getByRole("button", { name: "Geprüft, weiter" }).click();
  if (next) await page.getByRole("region", { name: next }).waitFor();
}

// 1. A guest buys in the storefront; the order arrives in Studio.
await journey("purchase", "de-DE", async (page) => {
  const shop = shops.purchase;
  await page.goto(`${base}/products/coat?shop=${shop.id}`);
  await declineOptionalTracking(page);
  await page.getByRole("button", { name: "In den Warenkorb" }).click();
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await guestDetails(checkout, "guest-journey@example.test");
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen · 249,00 €/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const number = (
    await page
      .getByText(/^JOURNE-[0-9a-f]+$/)
      .first()
      .textContent()
  ).trim();
  await signIn(page, shop, "orders");
  await page.getByRole("button", { name: new RegExp(number) }).waitFor();
  await openOnlyOrder(page);
  assert.equal(
    await page.getByRole("heading", { name: number }).count(),
    1,
    "Studio opens the storefront's order",
  );
  await page.getByRole("heading", { name: "Eingegangen" }).waitFor();
});

// 2. The merchant refunds a captured provider payment in Studio.
await journey("refund", "de-DE", async (page) => {
  const shop = shops.refund;
  const { number, attempt, amountMinor, shopper } = shop.order;
  await signIn(page, shop, "orders");
  await openOnlyOrder(page);
  await page.getByRole("heading", { name: number }).waitFor();
  const amount = (amountMinor / 100).toFixed(2).replace(".", ",");
  await page.getByRole("textbox", { name: /^Betrag erstatten/ }).fill(amount);
  await page
    .getByRole("button", { name: "Betrag erstatten", exact: true })
    .click();
  let payment;
  for (let i = 0; i < 60; i++) {
    const response = await page.request.get(
      `${base}/store-api/payments/${attempt}`,
      { headers: shopper },
    );
    payment = response.ok() ? await response.json() : null;
    if (payment?.state === "refunded") break;
    await page.waitForTimeout(250);
  }
  assert.equal(payment?.state, "refunded", JSON.stringify(payment));
  assert.equal(payment.refundedMinor, amountMinor);
  // After a reload the order stays open and shows the refunded ledger.
  await page.reload();
  await page.getByRole("heading", { name: number }).waitFor();
  await page.getByText("Erstattet", { exact: true }).first().waitFor();
});

// 3. A content edit saves while an order changes stock; stock is never overwritten.
await journey("product-edit-while-orders-arrive", "de-DE", async (page) => {
  const shop = shops.edit;
  const before = await api(page, shop, "/api/merchant/products/bag");
  await signIn(page, shop, "productData&entity=bag");
  const name = page.getByRole("textbox", { name: "Name", exact: true });
  await name.waitFor();
  await name.fill("Everyday Ledertasche Journey");
  const order = await storeOrder(page, shop, "bag");
  assert.ok(order.orderNumber ?? order.id, "The parallel order was placed");
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page
    .getByRole("button", { name: "Produkt speichern" })
    .and(page.locator("[disabled]"))
    .waitFor();
  const after = await api(page, shop, "/api/merchant/products/bag");
  assert.equal(after.translations.de.name, "Everyday Ledertasche Journey");
  assert.equal(
    after.commerce.stock,
    before.commerce.stock - 1,
    "The editor kept the order's stock decrement",
  );
});

// 4. The merchant installs an app after reviewing its permissions.
await journey("app-installation", "de-DE", async (page) => {
  const shop = shops.apps;
  await signIn(page, shop, "apps");
  const card = page
    .locator("article, section, li")
    .filter({
      has: page.getByRole("heading", { name: "Produkt personalisieren" }),
    })
    .last();
  await card.getByRole("button", { name: "Installieren" }).click();
  const review = page.getByRole("dialog", {
    name: "App-Berechtigungen prüfen",
  });
  await review
    .getByRole("heading", { name: "Bereit zur Installation" })
    .waitFor();
  await review.getByRole("button", { name: "Installieren" }).click();
  // Studio opens the installed app's details.
  await review.waitFor({ state: "hidden" });
  await page.getByText("Aktivität & Limits").waitFor();
  const apps = await api(page, shop, "/api/apps");
  assert.ok(
    apps.packages.some((app) => app.id === "engraving"),
    JSON.stringify(apps.packages.map((app) => app.id)),
  );
});

// 5. A Spanish main language with a fifth content language: a merchant translation
//    reaches the storefront and untranslated text inherits Spanish, not English.
await journey("non-english-main-language", "de-DE", async (page) => {
  const shop = shops.language;
  await signIn(page, shop, "productData&entity=bag");
  await page
    .getByRole("combobox", { name: "Inhaltssprache" })
    .selectOption({ label: "Italienisch (Italien)" });
  const name = page.getByRole("textbox", { name: "Name", exact: true });
  await name.fill("Borsa di tutti i giorni");
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page
    .getByRole("button", { name: "Produkt speichern" })
    .and(page.locator("[disabled]"))
    .waitFor();
  const saved = await api(page, shop, "/api/merchant/products/bag");
  const italian = Object.entries(saved.translations).find(([key]) =>
    key.startsWith("it"),
  )?.[1];
  assert.equal(italian?.name, "Borsa di tutti i giorni");
  assert.ok(
    !italian?.description,
    "An untouched field inherits; it is not saved as a fabricated translation",
  );
  const spanish = saved.translations.es;
  const shopper = await browser.newContext({ locale: "it-IT" });
  try {
    const store = await shopper.newPage();
    await store.goto(`${base}/products/bag?shop=${shop.id}&language=it-IT`);
    await store
      .getByRole("heading", { name: "Borsa di tutti i giorni", level: 1 })
      .waitFor();
    await store.getByText(spanish.description).first().waitFor();
  } finally {
    await shopper.close();
  }
});

// 6. First-run setup: the merchant enters the company details of a new shop. A country
//    typed or autofilled as text is never shown as chosen while the save omits it.
await journey("first-run-company-details", "de-DE", async (page) => {
  const shop = shops.setup;
  await signIn(page, shop);
  await page.getByRole("button", { name: "Los geht’s" }).click();
  const form = await companyDetails(page);
  const country = form.getByRole("combobox");
  const save = form.getByRole("button", { name: /speichern/ });
  // Unfinished text that names no country is cleared, and the error names the field.
  await country.fill("Deutsch");
  await form.getByLabel("Postleitzahl", { exact: true }).click();
  assert.equal(await country.inputValue(), "");
  await save.click();
  await form.getByText("Wähle das Land aus der Liste").waitFor();
  // The full name, typed or autofilled in any language, is the country.
  await country.fill("Germany");
  await form.getByLabel("Postleitzahl", { exact: true }).click();
  await form.getByText("Deutschland", { exact: true }).waitFor();
  await save.click();
  await page
    .getByText("Wähle das Land aus der Liste")
    .waitFor({ state: "hidden" });
  await expectSaved(page, shop);
});

// 7. Complete first-run setup: company, a further content language, shipping and
//    payment activation and the first product, each area marked as reviewed.
await journey("first-run-setup", "de-DE", async (page) => {
  const shop = shops.onboarding;
  await signIn(page, shop);
  await page.getByRole("button", { name: "Los geht’s" }).click();
  // Company details.
  const form = await companyDetails(page);
  await form.getByRole("combobox").fill("Deutschland");
  await form.getByLabel("Postleitzahl", { exact: true }).click();
  await form.getByRole("button", { name: /speichern/ }).click();
  await expectSaved(page, shop);
  // Languages and markets: Italian becomes a content language.
  await page.getByRole("button", { name: "Sprachen und Märkte" }).click();
  await page.getByRole("heading", { name: "Sprachen", level: 2 }).waitFor();
  await page
    .getByRole("textbox", { name: "Sprache ergänzen (z. B. it-IT)" })
    .fill("it-IT");
  await page.getByRole("button", { name: "+ Hinzufügen" }).click();
  await page.getByRole("button", { name: "Änderungen speichern" }).click();
  await eventually(
    page,
    () => api(page, shop, "/api/merchant/commerce"),
    (config) => config.data.locales.includes("it-IT"),
    "Italian was never saved as a content language",
  );
  await studioNavigation(page, "Unternehmen einrichten").click();
  await reviewed(page, "Deine ersten Produkte");
  // The first product, in the shop's main language.
  await page.getByRole("button", { name: "Produkte öffnen" }).click();
  await page.getByRole("button", { name: "+ Produkt anlegen" }).click();
  await mainContentLanguage(page);
  await page
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Linen Shirt");
  await page.getByRole("textbox", { name: "Produktnummer" }).fill("FIRST-1");
  await page.getByRole("checkbox", { name: "Aktiv", exact: true }).check();
  await page.getByRole("tab", { name: "Preise & Bestand" }).click();
  await page.getByRole("spinbutton", { name: "Preis", exact: true }).fill("39");
  await page.getByRole("spinbutton", { name: "Bestand" }).fill("5");
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page.waitForURL(/entity=/);
  const [first] = await findProducts(page, shop, "FIRST-1");
  assert.ok(first, "The first product was saved");
  const product = await api(page, shop, `/api/merchant/products/${first.id}`);
  assert.equal(product.translations.en.name, "Linen Shirt");
  assert.equal(product.commerce.price, 39);
  assert.equal(product.catalog.active, true);
  await studioNavigation(page, "Unternehmen einrichten").click();
  await reviewed(page, "So sieht dein Shop aus");
  await reviewed(page, "Vom Warenkorb zur Bestellung");
  // Shipping and payment activation.
  await page.getByRole("button", { name: "Versand einrichten" }).click();
  await page.getByRole("button", { name: /^Expressversand/ }).click();
  await page.getByRole("checkbox", { name: "Aktiv", exact: true }).check();
  await page.getByRole("button", { name: "Änderungen speichern" }).click();
  await eventually(
    page,
    () => api(page, shop, "/api/merchant/commerce"),
    (config) =>
      config.data.shipping.find((method) => method.id === "express").active,
    "Express shipping was never activated",
  );
  await page
    .getByRole("navigation", { name: "Einstellungen" })
    .getByRole("button", { name: /^Zahlungsart/ })
    .click();
  await page.getByRole("button", { name: /^Rechnung/ }).click();
  await page.getByRole("checkbox", { name: "Aktiv", exact: true }).check();
  await page.getByRole("button", { name: "Änderungen speichern" }).click();
  await eventually(
    page,
    () => api(page, shop, "/api/merchant/commerce"),
    (config) =>
      config.data.payments.find((method) => method.id === "invoice").active,
    "Invoice payment was never activated",
  );
  await studioNavigation(page, "Unternehmen einrichten").click();
  await reviewed(page, "Klare Informationen für Kunden");
  await reviewed(page, "Jetzt selbst Kunde sein");
  await reviewed(page);
  const workspace = await eventually(
    page,
    () => api(page, shop, "/api/studio/workspace"),
    (value) => value.data.setup?.reviewed?.length === 6,
    "Not all six setup areas were recorded as reviewed",
  );
  assert.ok(workspace.data.setup.reviewed.length === 6);
});

// 8. A product with size variants and their own prices.
await journey("product-variants-and-prices", "de-DE", async (page) => {
  const shop = shops.variants;
  await signIn(page, shop, "productData");
  await page.getByRole("button", { name: "+ Produkt anlegen" }).click();
  await mainContentLanguage(page);
  await page
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Journey Shirt");
  await page
    .getByRole("textbox", { name: "Produktnummer" })
    .fill("JOURNEY-SHIRT");
  await page.getByRole("tab", { name: "Preise & Bestand" }).click();
  await page.getByRole("spinbutton", { name: "Preis", exact: true }).fill("49");
  await page.getByRole("spinbutton", { name: "Bestand" }).fill("10");
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page.waitForURL(/entity=/);
  const parentId = new URL(page.url()).searchParams.get("entity");
  await page.getByRole("tab", { name: "Varianten" }).click();
  const variants = page.getByRole("tabpanel", { name: "Varianten" });
  await variants.getByText("Varianten hinzufügen").click();
  await variants.getByRole("textbox", { name: "Optionsgruppe" }).fill("Größe");
  await variants
    .getByRole("textbox", { name: "Werte, durch Kommas getrennt" })
    .fill("S, M");
  await variants
    .getByRole("button", { name: "Kombinationen erzeugen" })
    .click();
  await variants.getByRole("spinbutton", { name: "Preis 2" }).fill("55");
  await variants
    .getByRole("button", { name: /^Ausgewählte Varianten anlegen/ })
    .click();
  await variants
    .getByRole("heading", { name: "Vorhandene Varianten (2)" })
    .waitFor();
  const family = (
    await api(
      page,
      shop,
      `/api/merchant/products?limit=50&parentId=${parentId}`,
    )
  ).elements;
  assert.equal(family.length, 2, JSON.stringify(family));
  const prices = {};
  for (const element of family) {
    const variant = await api(
      page,
      shop,
      `/api/merchant/products/${element.id}`,
    );
    assert.equal(variant.catalog.parentId, parentId);
    prices[variant.catalog.options["Größe"]] = variant.commerce.price;
  }
  assert.deepEqual(prices, { S: 49, M: 55 });
});

// 9. Nested categories with an assigned product appear in the storefront navigation.
await journey("categories-in-storefront", "de-DE", async (page) => {
  const shop = shops.categories;
  await signIn(page, shop, "productData");
  await page.getByRole("tab", { name: "Kategorien" }).click();
  for (const [name, parent] of [
    ["Summer Edit", null],
    ["Linen", "Summer Edit"],
  ]) {
    await page.getByRole("button", { name: "+ Kategorie anlegen" }).click();
    await mainContentLanguage(page);
    await page.getByRole("textbox", { name: "Name", exact: true }).fill(name);
    // The parent is found by name on the server (the tree is loaded level by level).
    if (parent) {
      await page
        .getByRole("searchbox", { name: "Übergeordnete Kategorie suchen" })
        .fill(parent.slice(0, 6));
      await page.getByRole("option", { name: parent, exact: true }).click();
    }
    await page.getByRole("checkbox", { name: "Aktiv", exact: true }).check();
    await page.getByRole("button", { name: "Kategorie speichern" }).click();
    await page.getByRole("heading", { name, level: 2 }).waitFor();
  }
  await openArea(page, shop, "productData&entity=bag");
  await page.getByRole("tab", { name: "Kategorien & Kanäle" }).click();
  await page
    .getByRole("checkbox", { name: "Katalog / Summer Edit / Linen" })
    .check();
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page
    .getByRole("button", { name: "Produkt speichern" })
    .and(page.locator("[disabled]"))
    .waitFor();
  const categories = await api(page, shop, "/api/merchant/categories");
  const list = categories.elements ?? categories.categories ?? categories;
  const byName = (name) =>
    list.find((category) => category.data.translations.en?.name === name);
  const summer = byName("Summer Edit");
  const linen = byName("Linen");
  assert.ok(summer && linen, JSON.stringify(list).slice(0, 800));
  assert.equal(linen.parentId, summer.id);
  const bag = await api(page, shop, "/api/merchant/products/bag");
  assert.ok(bag.catalog.categoryIds.includes(linen.id));
  // The storefront shows the parent, then its child, with the assigned product.
  await page.goto(`${base}/?shop=${shop.id}`);
  await declineOptionalTracking(page);
  const collection = page
    .getByRole("navigation", { name: "Kollektion" })
    .first();
  await collection.getByRole("button", { name: "Summer Edit" }).click();
  await collection.getByRole("button", { name: "Linen" }).click();
  await page.getByRole("heading", { name: "Linen", level: 3 }).waitFor();
  await page
    .getByRole("article")
    .getByRole("heading", { name: "Everyday Ledertasche" })
    .waitFor();
});

// 10. A coupon created in Studio applies in the storefront cart and in the order.
await journey("coupon-in-cart", "de-DE", async (page) => {
  const shop = shops.promotion;
  await signIn(page, shop, "automation");
  await page.getByRole("button", { name: "Gutscheine & Aktionen" }).click();
  await page.getByRole("button", { name: "+ Neu anlegen" }).click();
  await page.getByRole("textbox", { name: "Referenz" }).fill("journey_ten");
  await page
    .getByRole("textbox", { name: "Titel" })
    .fill("Journey ten percent");
  await page.getByRole("textbox", { name: "Gutscheincode" }).fill("JOURNEY10");
  await page.getByRole("button", { name: "Konfiguration speichern" }).click();
  await eventually(
    page,
    () => api(page, shop, "/api/automation"),
    (value) => JSON.stringify(value).includes("JOURNEY10"),
    "The coupon was never saved",
  );
  await page.goto(`${base}/products/coat?shop=${shop.id}`);
  await declineOptionalTracking(page);
  await page.getByRole("button", { name: "In den Warenkorb" }).click();
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await checkout.locator("summary", { hasText: "Gutscheincode" }).click();
  await checkout
    .getByRole("textbox", { name: "Gutscheincode" })
    .fill("JOURNEY10");
  await checkout.getByRole("button", { name: "Code einlösen" }).click();
  await checkout.getByText("JOURNEY10 · Rabatt angewendet").waitFor();
  await checkout.getByText("−24,90 €").waitFor();
  await guestDetails(checkout, "coupon-journey@example.test");
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen · 224,10 €/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const orders = await api(page, shop, "/api/merchant/orders");
  const order = (orders.elements ?? orders.orders)[0];
  assert.equal(order.amountTotal, 224.1, JSON.stringify(order).slice(0, 800));
});

// 11. B2B: the merchant answers a company buyer's quote request; the buyer's cart
//     then carries the negotiated price.
await journey("b2b-quote", "de-DE", async (page) => {
  const shop = shops.b2b;
  const { id, cartRevision, buyer } = shop.quote;
  await signIn(page, shop, "b2bQuotes");
  const request = page
    .locator("article")
    .filter({ hasText: "Bitte ein Angebot für drei Taschen" });
  await request
    .getByRole("spinbutton", { name: /Bruttopreis pro Stück/ })
    .fill("14000");
  await request
    .getByRole("textbox", { name: "Nachricht" })
    .fill("Gerne zu 140 € pro Stück");
  await request.getByRole("button", { name: "Angebot senden" }).click();
  await request.getByText("Angebot gesendet").waitFor();
  const quotes = await api(page, shop, "/api/b2b/quotes.merchant", {
    method: "POST",
    data: {},
  });
  const quote = quotes.elements.find((element) => element.id === id);
  assert.equal(quote.state, "offered", JSON.stringify(quote).slice(0, 400));
  assert.deepEqual(quote.data.lines, [
    { grossMinor: 14000, id: "bag", quantity: 3 },
  ]);
  // The buyer accepts on the original cart through the Store API.
  const accepted = await page.request.post(
    `${base}/store-api/b2b/quote.accept`,
    {
      data: { id, revision: quote.revision, cartRevision },
      headers: buyer,
    },
  );
  assert.equal(accepted.status(), 200, await accepted.text());
  const cart = await accepted.json();
  assert.equal(cart.b2b.quoteId, id);
  // Company buyers see net prices: the agreed 140,00 € gross per bag is 117,65 € net.
  const line = cart.lineItems.find((item) => item.id === "bag");
  assert.equal(line.quantity, 3);
  assert.equal(line.price.unitPrice, 117.65, JSON.stringify(line.price));
});

// 12. A cash sale on the POS register; the order and stock change are recorded.
await journey("pos-sale", "de-DE", async (page) => {
  const shop = shops.pos;
  await signIn(page, shop, "pos");
  await page
    .getByRole("button", { name: "Produkt hinzufügen: Everyday Ledertasche" })
    .click();
  await page.getByRole("heading", { name: "1 Artikel", exact: true }).waitFor();
  await page.getByRole("textbox", { name: "Erhaltenes Bargeld" }).fill("200");
  await page.getByRole("button", { name: "Verkauf abschließen" }).click();
  await page.getByRole("heading", { name: "Verkauf erfasst" }).waitFor();
  await page.getByText("Wechselgeld · 31,00 €").waitFor();
  const number = (
    await page
      .getByText(/^JOURNE-[0-9a-f]+$/)
      .first()
      .textContent()
  ).trim();
  const orders = await api(page, shop, "/api/merchant/orders");
  const order = (orders.elements ?? orders.orders).find(
    (element) => element.orderNumber === number,
  );
  assert.ok(order, `POS order ${number}`);
  const detail = await api(page, shop, `/api/merchant/orders/${order.id}`);
  assert.equal(detail.channel, "pos");
  assert.equal(detail.amountTotal, 169);
  const bag = await api(page, shop, "/api/merchant/products/bag");
  assert.equal(bag.commerce.stock, 29, "The sale took one bag from stock");
});

/** Opens one part of the App Studio editor. */
async function openStudioSection(page, name) {
  await selectStartingWith(
    page.getByRole("combobox", { name: "App Studio" }),
    name,
  );
}

/** Saves the canvas as an immutable version. */
async function saveVersion(page) {
  await page.getByRole("button", { name: "Neue Version speichern" }).click();
  await page
    .getByRole("status")
    .filter({ hasText: "Version gespeichert" })
    .waitFor();
}

/** Installs the newest saved version into the selected sandbox after its check. */
async function installInSandbox(page) {
  await openStudioSection(page, "Versionen & Releases");
  const version = page.locator(".app-version-row").first();
  await version
    .getByRole("button", { name: "Vor Installation prüfen" })
    .click();
  await version
    .getByRole("heading", { name: "Bereit zur Installation" })
    .waitFor();
  await version
    .getByRole("button", { name: "Prüfen & in Sandbox installieren" })
    .click();
  await version.getByText("In Sandbox installiert").waitFor();
}

/** Runs the five reviews of the newest version; the browser runner measures its views meanwhile. */
async function reviewVersion(page) {
  const version = page.locator(".app-version-row").first();
  await version.getByText("Prüfungen anzeigen").click();
  return passReviews(version);
}

/** Starts the five reviews shown in this part of the page and waits until each lets the version through. */
async function passReviews(version) {
  await version
    .getByText("Diese Version kann noch nicht live gehen.")
    .waitFor();
  assert.equal(await version.getByText("Fehlt", { exact: true }).count(), 5);
  await version.getByRole("button", { name: "Prüfungen starten" }).click();
  // The start button waits as long as one of the five still runs.
  await version
    .getByRole("button", { name: "Prüfungen starten", disabled: false })
    .waitFor({ timeout: 180000 });
  assert.deepEqual(
    await version
      .getByRole("listitem")
      .filter({ hasText: /Nicht bestanden|Fehlt/ })
      .allInnerTexts(),
    [],
    "Every review lets this version through",
  );
  await version
    .getByText("Alle fünf Prüfungen erlauben die Veröffentlichung.")
    .waitFor();
  return version;
}

/** Reviews the difference to the live shop and publishes only this app package. */
async function releaseApp(page) {
  await page.getByRole("button", { name: "Änderungen prüfen" }).click();
  await page
    .getByRole("button", { name: "Diese App-Version veröffentlichen" })
    .click();
  await page
    .getByRole("status")
    .filter({ hasText: "Ausgewählte Änderungen veröffentlicht" })
    .waitFor();
}

/** Another guest puts bags into the live cart and reads the shown total. */
async function guestCart(shop, name, quantity = 1) {
  const context = await browser.newContext({ locale: "de-DE" });
  try {
    const guest = await context.newPage();
    guest.setDefaultTimeout(20000);
    await guest.goto(`${base}/products/bag?shop=${shop.id}`);
    await declineOptionalTracking(guest);
    const amount = guest.getByRole("spinbutton", { name: "Menge" });
    if (quantity > 1) await amount.fill(String(quantity));
    const answer = guest.waitForResponse(
      (response) =>
        response.request().method() === "PUT" &&
        response.url().endsWith("/store-api/checkout/cart"),
    );
    await guest.getByRole("button", { name: "In den Warenkorb" }).click();
    const cart = await (await answer).json();
    const checkout = guest.getByRole("dialog", { name: "Zur Kasse" });
    await checkout.waitFor();
    await capture(guest, name);
    return { cart, text: await checkout.innerText() };
  } finally {
    await context.close();
  }
}

/** The installed package whose ID starts with `prefix`, in the live shop or a sandbox. */
async function installedApp(page, shop, prefix, tenant = shop.id) {
  const { packages } = await api(page, shop, "/api/apps", {}, tenant);
  return packages.find((app) => app.id.startsWith(prefix));
}

// 13. App Studio: a template is edited, tried in the private preview, saved, installed in a sandbox and released.
await journey("app-studio-template", "de-DE", async (page) => {
  const shop = shops.appstudio;
  await signIn(page, shop, "developers");
  await page.getByRole("button", { name: /^Retouren-Arbeitsbereich/ }).click();
  await page
    .getByRole("heading", { name: "Retouren-Arbeitsbereich", level: 1 })
    .waitFor();
  await page
    .getByRole("textbox", { name: "Name der Sandbox" })
    .fill("Journey Apps");
  await page.getByRole("button", { name: "Sandbox anlegen" }).click();
  // The person renames the save button on the canvas.
  await page.getByRole("button", { name: "Bearbeiten" }).first().click();
  const canvas = page.getByLabel("Visuelle Arbeitsfläche", { exact: true });
  await canvas.getByText("Datensatz speichern").first().click();
  const title = page
    .locator(".app-inspector")
    .getByRole("textbox", { name: "Titel" })
    .first();
  assert.equal(await title.inputValue(), "Datensatz speichern");
  await title.fill("Retourenfall sichern");
  // The private preview runs the edited definition without saving a version.
  await page
    .getByRole("button", { name: "Funktionierende Sandbox-Vorschau" })
    .click();
  const preview = page.locator(".app-sandbox-preview");
  await preview.getByRole("button", { name: "Retourenfall sichern" }).waitFor();
  await capture(page, "app-studio-preview");
  assert.equal(
    (await api(page, shop, "/api/developer")).builds.length,
    0,
    "A preview saves no version",
  );
  await page.getByRole("button", { name: "Gestaltung", exact: true }).click();
  await saveVersion(page);
  await installInSandbox(page);
  const sandbox = await sandboxId(page, shop, "Journey Apps");
  const staged = await installedApp(page, shop, "returns_", sandbox);
  assert.ok(staged, "The version is installed in the sandbox");
  assert.equal(
    await installedApp(page, shop, "returns_"),
    undefined,
    "The sandbox installation stays out of the live shop",
  );
  // Without its reviews the version stays private.
  await page.getByRole("button", { name: "Änderungen prüfen" }).click();
  await page
    .getByRole("button", { name: "Diese App-Version veröffentlichen" })
    .click();
  await page.locator(".app-error").waitFor();
  assert.equal(await installedApp(page, shop, "returns_"), undefined);
  const reviewed = await reviewVersion(page);
  await reviewed.getByText("In Chromium gemessen").waitFor();
  await capture(page, "app-release-reviews");
  await releaseApp(page);
  const live = await installedApp(page, shop, "returns_");
  assert.ok(live, "The release installs the app in the live shop");
  assert.equal(live.version, staged.version);
  const button = live.manifest.views[0].blocks.find(
    (block) => block.kind === "button",
  );
  assert.equal(button.title.de, "Retourenfall sichern");
  assert.equal(button.title.en, "Save record", "Other languages stay");
});

// 13b. A Wasm app: its rule is changed in the module source, the test bench shows which
//      situations now differ, the merchant takes over the new results, and the
//      storefront cart follows the rule only after the release.
await journey("app-studio-wasm", "de-DE", async (page) => {
  const shop = shops.appwasm;
  const before = await guestCart(shop, "app-wasm-cart-before");
  assert.equal(before.cart.price.totalMinor, "16900");
  await signIn(page, shop, "developers");
  await page.getByRole("button", { name: /^Retouren-Arbeitsbereich/ }).click();
  await page
    .getByRole("textbox", { name: "Name der Sandbox" })
    .fill("Journey Regeln");
  await page.getByRole("button", { name: "Sandbox anlegen" }).click();
  await page.getByRole("button", { name: "KI-Assistent" }).first().click();
  await page.getByText("Schema & manueller Import").click();
  await page
    .getByRole("textbox", { name: "Paketvertrag" })
    .fill(
      readFileSync("extensions/apps/snapshot-pricing/manifest.json", "utf8"),
    );
  await page
    .getByRole("button", { name: "Agent-JSON auf Arbeitsfläche übernehmen" })
    .click();
  await page
    .getByRole("button", { name: "Diesen Vorschlag übernehmen" })
    .click();
  // One percent becomes two percent in the source of the module.
  await openStudioSection(page, "Verbindungen");
  await page.getByText("Servermodule", { exact: true }).first().click();
  const source = page.getByRole("textbox", {
    name: "WIT-Komponentenquelle (WAT)",
  });
  const original = await source.inputValue();
  const changed = original.replace(
    "i64.const 100 i64.div_s",
    "i64.const 50 i64.div_s",
  );
  assert.notEqual(changed, original);
  await source.fill(changed);
  await page.getByRole("button", { name: "Testsituationen ausführen" }).click();
  await page
    .getByText(/^3 von 5 Situationen liefern ein anderes Ergebnis/)
    .waitFor();
  const onePercent = page
    .locator(".vy-card")
    .filter({ has: page.getByRole("heading", { name: "Ein Prozent" }) })
    .last();
  assert.match(
    await onePercent.getByLabel("Ergebnis").innerText(),
    /^Erwartet\s+1,00\s€ · angenommen[^]*Beobachtet\s+2,00\s€ · angenommen/,
  );
  await capture(page, "app-test-bench-differs");
  // A definition whose situations differ cannot become a version.
  await page.getByRole("button", { name: "Neue Version speichern" }).click();
  await page.locator(".app-error").waitFor();
  assert.equal(
    (await api(page, shop, "/api/developer")).builds.length,
    1,
    "Only the imported version is stored",
  );
  const adopt = page.getByRole("button", {
    name: "Beobachtetes Ergebnis als erwartet übernehmen",
  });
  while (await adopt.count()) {
    await adopt.first().click();
    // Every edit of the definition discards the shown result, so the situations run again.
    await page
      .getByRole("button", { name: "Testsituationen ausführen" })
      .click();
    await page
      .locator(".vy-notice")
      .filter({ hasText: /Situation/ })
      .waitFor();
  }
  await page
    .getByText("Jede Situation liefert ihr erwartetes Ergebnis.")
    .waitFor();
  await capture(page, "app-test-bench-passes");
  await saveVersion(page);
  await installInSandbox(page);
  const sandbox = await sandboxId(page, shop, "Journey Regeln");
  assert.ok(await installedApp(page, shop, "snapshot_pricing", sandbox));
  assert.equal(await installedApp(page, shop, "snapshot_pricing"), undefined);
  const staged = await guestCart(shop, "app-wasm-cart-staged");
  assert.deepEqual(
    [staged.cart.price.totalMinor, staged.cart.appHookOutcomes],
    ["16900", []],
    "The live cart ignores the sandbox app",
  );
  await reviewVersion(page);
  await releaseApp(page);
  // Two percent of 169.00 raise the price, of 172.38 the discount and of 168.94 the shipping.
  const after = await guestCart(shop, "app-wasm-cart-after");
  assert.deepEqual(
    after.cart.appHookOutcomes.map(({ app, hook, minor }) => [
      app,
      hook,
      minor,
    ]),
    [
      ["snapshot_pricing", "price", 338],
      ["snapshot_pricing", "discount", 344],
      ["snapshot_pricing", "shipping", 337],
      ["snapshot_pricing", "validation", 0],
    ],
  );
  assert.equal(after.cart.price.totalMinor, "17231");
  assert.match(
    after.text,
    /Gesamtbetrag\s+172,31\s€/,
    "The shopper sees the total",
  );
});

// 13c. A service app: the Studio shows what the operator approved, calls the sandbox
//      service with sample input and releases the version to the live service.
await journey("app-studio-service", "de-DE", async (page) => {
  const shop = shops.appservice;
  const app = shop.manifest.id;
  await signIn(page, shop, "developers");
  await page.getByRole("button", { name: /^Retouren-Arbeitsbereich/ }).click();
  await page
    .getByRole("textbox", { name: "Name der Sandbox" })
    .fill("Journey Dienst");
  await page.getByRole("button", { name: "Sandbox anlegen" }).click();
  await page.getByRole("button", { name: "KI-Assistent" }).first().click();
  await page.getByText("Schema & manueller Import").click();
  await page
    .getByRole("textbox", { name: "Paketvertrag" })
    .fill(JSON.stringify(shop.manifest));
  await page
    .getByRole("button", { name: "Agent-JSON auf Arbeitsfläche übernehmen" })
    .click();
  // Both endpoints accept exactly this version; the call needs an installation in the sandbox.
  const approved = page.getByText("Für diese Version freigegeben");
  await approved.first().waitFor();
  assert.equal(await approved.count(), 2);
  await page
    .getByRole("button", {
      name: "In der Sandbox installieren und ausprobieren",
    })
    .click();
  await page.getByLabel("Eingabe (JSON)").fill('{"payload": {"order": 7}}');
  await page.getByRole("button", { name: "Sandbox-Dienst aufrufen" }).click();
  const answer = page
    .getByRole("status")
    .filter({ hasText: "Antwort des Sandbox-Dienstes" });
  await answer.waitFor();
  assert.match(await answer.innerText(), /"answeredBy": "sandbox"/);
  await capture(page, "app-service-call");
  assert.equal(await installedApp(page, shop, app), undefined);
  await page
    .getByRole("button", { name: "Diesen Vorschlag übernehmen" })
    .click();
  await openStudioSection(page, "Versionen & Releases");
  await capture(page, "app-service-versions");
  await reviewVersion(page);
  await releaseApp(page);
  assert.equal(
    (await installedApp(page, shop, app)).version,
    shop.manifest.version,
  );
  // The released app needs the merchant's own account before its live service is called.
  const settings = `/api/apps/${app}/settings`;
  const { digest } = await api(page, shop, settings);
  await api(page, shop, settings, {
    method: "PUT",
    data: {
      revision: 0,
      digest,
      approve: true,
      values: { api_token: "journey-merchant-account" },
    },
  });
  assert.deepEqual(
    await api(page, shop, `/api/apps/${app}/actions/synchronize`, {
      method: "POST",
      data: { payload: { order: 8 } },
    }),
    { answeredBy: "live" },
  );
});

// 13d. A checkout rule described in words: a condition nobody knows at checkout is refused with its reason, the next
//      brief becomes a program the runner builds, its examples hold a changed program back, and only the reviewed
//      version changes the live cart. The native modules of the server show their contract beside it.
await journey("app-studio-author", "de-DE", async (page) => {
  const shop = shops.appauthor;
  const builds = async () => (await api(page, shop, "/api/developer")).builds;
  const total = async (name, pieces) => {
    const { cart } = await guestCart(shop, name, pieces);
    return cart.price.totalMinor;
  };
  await signIn(page, shop, "developers");
  await page.getByRole("textbox", { name: "App-Name" }).fill("Mengenrabatt");
  await page
    .getByRole("textbox", { name: "Was soll deine App tun?" })
    .fill("Montags 5 Prozent Rabatt auf alles.");
  await page.getByRole("button", { name: "Mit KI vorbereiten" }).click();
  const propose = page.getByRole("button", { name: "Vorschlag vorbereiten" });
  await propose.click();
  const refused = page
    .locator(".vy-notice")
    .filter({ hasText: "App Studio kann das nicht bauen" });
  await refused.waitFor();
  assert.match(await refused.innerText(), /montags/);
  await capture(page, "app-author-not-possible");
  assert.equal((await builds()).length, 0, "A refused brief starts no build");
  await refused.getByRole("button", { name: "Schließen" }).click();
  await page
    .getByRole("textbox", { name: "Was möchtest du ändern?" })
    .fill("Ab 10 Stück eines Artikels 1 Euro Rabatt je Stück.");
  await propose.click();
  await page
    .getByRole("button", { name: "Diesen Vorschlag übernehmen" })
    .click({ timeout: 120000 });
  // The program is readable, and a person may change it; the server builds it before it runs.
  await openStudioSection(page, "Verbindungen");
  await page.getByText("Servermodule", { exact: true }).first().click();
  const program = page.getByRole("textbox", {
    name: "Programm der Regel (TypeScript)",
  });
  const written = await program.inputValue();
  assert.match(written, /DISCOUNT_PER_PIECE = 100;/);
  const build = page.getByRole("button", { name: "Programm bauen" });
  const runExamples = page.getByRole("button", {
    name: "Testsituationen ausführen",
  });
  await program.fill(
    written.replace("DISCOUNT_PER_PIECE = 100;", "DISCOUNT_PER_PIECE = 200;"),
  );
  await page.getByText("Das Programm hat sich geändert.").waitFor();
  await build.click();
  await page
    .getByText("Das Programm hat sich geändert.")
    .waitFor({ state: "detached", timeout: 120000 });
  await runExamples.click();
  // Twice the discount changes nothing for nine pieces and for the cart whose discount is capped at its goods.
  await page
    .getByText(/^5 von 7 Situationen liefern ein anderes Ergebnis/)
    .waitFor();
  await capture(page, "app-author-program");
  await program.fill(written);
  await build.click();
  await page
    .getByText("Das Programm hat sich geändert.")
    .waitFor({ state: "detached", timeout: 120000 });
  await runExamples.click();
  await page
    .getByText("Jede Situation liefert ihr erwartetes Ergebnis.")
    .waitFor();
  await saveVersion(page);
  await installInSandbox(page);
  assert.equal(await total("app-author-cart-staged", 10), "169000");
  const version = await reviewVersion(page);
  // A rule has no view, so the interface review has nothing to measure.
  assert.equal(await version.getByText("Nichts zu prüfen").count(), 1);
  assert.equal(
    await version.getByText("Bestanden", { exact: true }).count(),
    4,
  );
  await capture(page, "app-author-reviews");
  await releaseApp(page);
  assert.equal(await total("app-author-cart-nine", 9), "152100");
  assert.equal(await total("app-author-cart-ten", 10), "168000");

  await page.getByRole("button", { name: "System", exact: true }).click();
  const module = page
    .locator(".vy-card")
    .filter({
      has: page.getByRole("heading", { name: /^Native Module \(\d+\)/ }),
    })
    .locator("details")
    .filter({ has: page.getByText("shipping", { exact: true }) });
  await module.locator("summary").first().click();
  await module.getByRole("button", { name: "Vertrag testen" }).click();
  await module
    .getByText(/^Der laufende Server erfüllt alle \d+ Punkte dieses Vertrags\./)
    .waitFor();
  await module
    .getByRole("textbox", { name: "Was soll sich an diesem Modul ändern?" })
    .fill("Liefertage am Wochenende");
  await module
    .getByRole("button", { name: "Coding-Aufgabe erstellen" })
    .click();
  // What an agent hands in names another source than the running one, so it is not installed.
  const { shipping } = JSON.parse(
    readFileSync("src/project/catalog.json", "utf8"),
  );
  await module
    .getByRole("textbox", { name: "Ergebnis einfügen" })
    .fill(JSON.stringify({ ...shipping, sourceHash: "1".repeat(64) }));
  await module.getByRole("button", { name: "Änderungen prüfen" }).click();
  const handedIn = page
    .getByRole("listitem")
    .filter({ hasText: "111111111111" });
  await handedIn.getByText("Nicht installiert").waitFor();
  await capture(page, "app-author-native-module");
});

// 13b. The system index names every owner, and a capability of an installed app updates the draft without losing its texts.
// 13b. The system index names every owner and finds an app by need, a business model runs with the app bound to it, and a capability of an installed app updates the draft without losing its texts.
await journey("app-capabilities", "de-DE", async (page) => {
  const shop = shops.capabilities;
  const index = await api(page, shop, "/api/apps/system-index");
  await signIn(page, shop, "developers");
  await page.getByRole("button", { name: "System", exact: true }).click();
  await page
    .getByRole("heading", { name: `Module (${index.modules.length})` })
    .waitFor();
  await page.getByText(`Fingerabdruck ${index.digest.slice(0, 12)}`).waitFor();
  const search = page.getByRole("searchbox", {
    name: "Modul oder Operation suchen",
  });
  await search.fill("cart.create");
  // The native modules of the server have a list of their own below the index.
  const found = page
    .locator(".vy-card")
    .filter({ has: page.getByRole("heading", { name: /^Module \(\d+\)/ }) })
    .locator("details");
  const checkout = found.filter({ hasText: "checkout" });
  assert.equal(await found.count(), 1);
  await checkout.locator("summary").click();
  await checkout
    .getByRole("listitem")
    .filter({ hasText: "checkout.complete" })
    .getByText("Mit Freigabe")
    .waitFor();
  await capture(page, "system-index");
  await search.fill("returns_workspace");
  await page
    .locator("summary")
    .filter({ hasText: "app.returns_workspace" })
    .waitFor();
  // Slack is not installed here, and the need finds it.
  await search.fill("");
  await page
    .getByRole("textbox", { name: "Was soll der Shop können?" })
    .fill("Team bei großen Bestellungen benachrichtigen");
  await page.getByRole("button", { name: "Vorhandenes finden" }).click();
  const answer = page.locator("main details").first().locator("summary");
  await answer.filter({ hasText: "app.slack" }).waitFor();
  await answer.getByText("Installierbar", { exact: true }).waitFor();
  await capture(page, "system-index-need");

  // A business model offers the actions of the app the merchant chose for it.
  await openArea(page, shop, "modularCommerce");
  const combine = page.getByRole("region", {
    name: "Geschäftsmodelle kombinieren",
  });
  await combine.getByRole("checkbox", { name: /^Warenverkauf/ }).check();
  await combine
    .getByRole("checkbox", { name: /^Retouren-Arbeitsbereich/ })
    .check();
  await combine
    .getByRole("textbox", { name: "Modell-ID" })
    .fill("waren-retouren");
  await combine.getByRole("button", { name: "Erstellen und prüfen" }).click();
  await combine
    .locator("summary")
    .filter({ hasText: /^Admin/ })
    .click();
  await combine
    .locator("details[open]")
    .getByText("app.returns_workspace.save_entries")
    .first()
    .waitFor();
  await combine
    .getByRole("button", { name: "Gemeinsames Angebot veröffentlichen" })
    .click();
  const chosen = page.getByRole("region", { name: "Geschäftsmodell-Profil" });
  await chosen
    .getByRole("button", { name: "TaskSpec-Plan erzeugen" })
    .waitFor();
  await page.getByText(/^waren-retouren · [0-9a-f]{12}$/).waitFor();
  // Switched off, the app stops the plan, and the Studio names it.
  const switchApp = async (active) => {
    const { packages } = await api(page, shop, "/api/apps");
    const { revision } = packages.find((app) => app.id === "returns_workspace");
    await api(page, shop, "/api/apps/returns_workspace", {
      method: "PUT",
      data: { active, revision },
    });
  };
  await switchApp(false);
  await chosen.getByRole("button", { name: "TaskSpec-Plan erzeugen" }).click();
  await page
    .getByRole("alert")
    .filter({ hasText: "Dieses Modell kann in diesem Shop noch nicht laufen" })
    .getByText("app.returns_workspace ist hier nicht verfügbar", {
      exact: false,
    })
    .waitFor();
  assert.ok(
    await page.getByRole("alert").evaluate((alert) => {
      const { top, bottom } = alert.getBoundingClientRect();
      return top >= 0 && bottom <= innerHeight;
    }),
    "The reasons are outside the visible page",
  );
  await capture(page, "business-model-reasons");
  await switchApp(true);
  await chosen.getByRole("button", { name: "TaskSpec-Plan erzeugen" }).click();
  await page.getByText(/^waren-retouren · \w+ \(\d+\)$/).waitFor();
  await openArea(page, shop, "developers");

  await page.getByRole("button", { name: "App Studio", exact: true }).click();
  await page.getByRole("button", { name: /^Retouren-Arbeitsbereich/ }).click();
  await page
    .getByRole("heading", { name: "Retouren-Arbeitsbereich", level: 1 })
    .waitFor();
  await selectStartingWith(
    page.getByRole("combobox", { name: "App Studio" }),
    "App-Idee",
  );
  await page.getByText("Fähigkeitsvertrags-Inventar").click();
  await page.getByRole("button", { name: "Vertrags-Inventar laden" }).click();
  const capability = (name) =>
    page
      .locator("article > div")
      .filter({ hasText: `app.returns_workspace.${name}` })
      .getByRole("button");
  await capability("save_entries").click();
  await page
    .getByRole("status")
    .filter({ hasText: "Vertragsaktion save_entries zusammengeführt" })
    .waitFor();
  // A workflow is no action: the server refuses, and the Studio says why.
  await capability("workflow.entries").click();
  await page
    .getByRole("alert")
    .filter({ hasText: "Diese Fähigkeit ist keine einzelne App-Aktion" })
    .waitFor();
  await capture(page, "app-capabilities");
});

// 14. A change in a private sandbox meets what a colleague changed in the live shop: other parts stand together, the
//     same one waits for a choice. The release goes back in one step and leaves what was changed after it.
await journey("sandbox-release", "de-DE", async (page) => {
  const shop = shops.sandbox;
  await signIn(page, shop, "environments");
  await page
    .getByRole("textbox", { name: "Name der Sandbox" })
    .fill("Journey Release");
  await page.getByRole("button", { name: "Sandbox anlegen" }).click();
  await page.getByRole("button", { name: "Änderungen prüfen" }).waitFor();
  await page
    .getByRole("banner")
    .getByRole("combobox", { name: "Staging & Veröffentlichungen" })
    .selectOption({ label: "Journey Release" });
  await studioNavigation(page, "Produkte").click();
  await page
    .getByRole("button", { name: /^Everyday Ledertasche/ })
    .first()
    .click();
  await mainContentLanguage(page);
  await page
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Everyday Tote Released");
  await page.getByRole("button", { name: "Produkt speichern" }).click();
  await page
    .getByRole("button", { name: "Produkt speichern" })
    .and(page.locator("[disabled]"))
    .waitFor();
  const before = await api(page, shop, "/api/merchant/products/bag");
  assert.equal(
    before.translations.en.name,
    "Everyday Leather Tote",
    "The sandbox edit stays private until released",
  );
  /** What a colleague does in the live shop at the same time. */
  const colleague = async (edit) => {
    const product = await api(page, shop, "/api/merchant/products/bag");
    delete product.commerce.stock;
    edit(product);
    await api(page, shop, "/api/merchant/products/bag", {
      method: "PUT",
      data: product,
    });
  };
  await colleague((product) => {
    product.translations.en.name = "Everyday Bag";
    product.commerce.minPurchase = 2;
  });
  await studioNavigation(page, "Staging & Veröffentlichungen").click();
  await page.getByRole("button", { name: "Änderungen prüfen" }).click();
  const change = page
    .locator("main article")
    .filter({ hasText: "Everyday Tote Released" });
  const place = change.getByRole("group", { name: /Name/ });
  await place.getByText("Everyday Bag", { exact: true }).waitFor();
  assert.equal(
    await place.getByRole("radio", { name: /^Live-Shop/ }).isChecked(),
    true,
    "The live shop keeps its version until somebody chooses",
  );
  await change.evaluate((one) => one.scrollIntoView());
  await capture(page, "release-places");
  await place.getByRole("radio", { name: /^Sandbox/ }).check();
  await change.getByText("Genaue Änderungen ansehen").click();
  await change.getByText("product:bag").waitFor();
  await change.getByText('"name": "Everyday Tote Released"').first().waitFor();
  await change.getByRole("checkbox").check();
  await page
    .getByRole("button", { name: "Auswahl veröffentlichen · 1" })
    .click();
  await page
    .getByRole("status")
    .filter({ hasText: "Ausgewählte Änderungen veröffentlicht" })
    .waitFor();
  const after = await api(page, shop, "/api/merchant/products/bag");
  assert.equal(after.translations.en.name, "Everyday Tote Released");
  assert.equal(after.commerce.minPurchase, 2, "The colleague's change stays");

  // Afterwards the colleague changes the price; the release goes back and the price stays.
  await colleague((product) => (product.commerce.price += 1));
  const price = after.commerce.price + 1;
  await page.getByRole("button", { name: "Zurücknehmen", exact: true }).click();
  const back = page.getByRole("region", {
    name: /^Veröffentlichung vom .* zurücknehmen$/,
  });
  await back
    .getByRole("region", {
      name: "Kommt zurück, zusammen mit dem, was seitdem geändert wurde",
    })
    .getByText("Everyday Bag")
    .first()
    .waitFor();
  await back.evaluate((one) => one.scrollIntoView());
  await capture(page, "release-take-back");
  await back
    .getByRole("button", { name: "Freigeben und zurücknehmen: 1" })
    .click();
  await page
    .getByRole("status")
    .filter({ hasText: "Die Veröffentlichung wurde zurückgenommen" })
    .waitFor();
  const earlier = await api(page, shop, "/api/merchant/products/bag");
  assert.equal(earlier.translations.en.name, "Everyday Bag");
  assert.deepEqual(
    [earlier.commerce.price, earlier.commerce.minPurchase],
    [price, 2],
  );
  await page.getByText(/^Am .* zurückgenommen$/).waitFor();
  await page.getByText(/^Nimmt die Veröffentlichung vom .* zurück$/).waitFor();
  // The sandbox still has the change and can release it again.
  await page
    .locator("main article")
    .filter({ hasText: "Everyday Tote Released" })
    .getByRole("checkbox")
    .waitFor();

  // The way back is a release too. The name changed again since, so taking it back waits for a choice between both names.
  await colleague((product) => {
    product.translations.en.name = "Everyday Shopper";
  });
  await page
    .getByRole("button", { name: "Zurücknehmen", exact: true })
    .first()
    .click();
  const names = back
    .getByRole("region", { name: "Wartet auf dich" })
    .getByRole("group", { name: /Name/ });
  await names.getByText("Everyday Shopper", { exact: true }).waitFor();
  await names.getByRole("radio", { name: /^Vor der Veröffentlichung/ }).check();
  await back.getByRole("button", { name: "Mit dieser Auswahl prüfen" }).click();
  await back
    .getByRole("button", { name: "Freigeben und zurücknehmen: 1" })
    .click();
  await page
    .getByRole("status")
    .filter({ hasText: "Die Veröffentlichung wurde zurückgenommen" })
    .waitFor();
  const again = await api(page, shop, "/api/merchant/products/bag");
  assert.deepEqual(
    [again.translations.en.name, again.commerce.price],
    ["Everyday Tote Released", price],
  );
});

// 14a. A business model in the release: the review names the new version with the agreements
//      that keep their terms, the settings cannot go without it, and the release can be read again.
await journey("model-release", "de-DE", async (page) => {
  const shop = shops.tariff;
  const sold = async () => {
    const { models } = await api(page, shop, "/store-api/commerce/models");
    const model = models.find((one) => one.id === "heat-supply");
    return [model.version, model.offerPlan.lines[0].tariff.minorPerUnit];
  };
  await signIn(page, shop, "environments");
  const changes = page.locator("main article.release-change");
  const change = (kind) =>
    changes.filter({ has: page.getByText(kind, { exact: true }) });
  await change("Geschäftsmodell")
    .getByRole("checkbox", { name: "heat-supply, Version 2.0.0" })
    .waitFor();
  await change("Angebot")
    .getByRole("checkbox", { name: "heat-supply, Version 2.0.0" })
    .waitFor();
  await change("Seite").getByRole("checkbox", { name: "Wärme" }).waitFor();
  await change("Flow")
    .getByRole("checkbox", { name: "Wärmebestellungen kennzeichnen" })
    .waitFor();
  const settings = changes.filter({
    has: page.getByRole("checkbox", { name: "Shop-Einstellungen" }),
  });
  await settings
    .getByText(
      "Nach der Veröffentlichung im Verkauf: heat-supply, Version 2.0.0",
    )
    .waitFor();
  assert.equal(await changes.getByRole("checkbox").count(), 5);
  const kept =
    "2 offene Vereinbarungen bleiben auf heat-supply, Version 1.0.0, und behalten ihre Bedingungen.";
  await change("Geschäftsmodell").getByText(kept).waitFor();
  await settings.getByText(kept).waitFor();
  await change("Geschäftsmodell").evaluate((one) => one.scrollIntoView());
  await capture(page, "release-model-review");

  // The settings sell version 2, so they are released only together with it.
  await settings.getByRole("checkbox").check();
  await page
    .getByRole("button", { name: "Auswahl veröffentlichen · 1" })
    .click();
  await page
    .getByText(
      "heat-supply@2.0.0 ist weder live noch Teil dieser Veröffentlichung.",
    )
    .waitFor();
  assert.deepEqual(await sold(), ["1.0.0", 5]);
  await settings.getByText(/Lässt sich nur zusammen veröffentlichen/).waitFor();
  await settings.getByRole("button", { name: "Diese auch auswählen" }).click();
  await page
    .getByRole("button", { name: "Auswahl veröffentlichen · 3" })
    .waitFor();
  await page.getByRole("button", { name: "Alle auswählen" }).click();
  await page
    .getByRole("button", { name: "Auswahl veröffentlichen · 5" })
    .click();
  await page
    .getByRole("status")
    .filter({ hasText: "Ausgewählte Änderungen veröffentlicht" })
    .waitFor();
  assert.deepEqual(await sold(), ["2.0.0", 7]);
  await page.getByText("Keine unveröffentlichten Änderungen").waitFor();

  // What the shop consisted of after the release, in the words of the review.
  await page.getByRole("button", { name: "Inhalt anzeigen" }).click();
  const contents = page.getByRole("region", {
    name: /^Inhalt der Veröffentlichung vom/,
  });
  const changed = contents.getByRole("listitem");
  await changed
    .filter({ hasText: "heat-supply, Version 2.0.0" })
    .filter({ hasText: "Geschäftsmodell" })
    .getByText("Neu", { exact: true })
    .waitFor();
  await changed
    .filter({ hasText: "Wärme" })
    .filter({ hasText: "Seite" })
    .getByText("Geändert", { exact: true })
    .waitFor();
  await contents.getByText(/Softwareversion/).waitFor();
  await contents.getByText("Alles, woraus der Shop bestand").click();
  await contents.getByText("Geschäftsmodell · 2").click();
  await contents.getByText("model:heat-supply@1.0.0").waitFor();
  await capture(page, "release-model-contents");
});

// 14b. Simulator: a rental business with four roles runs in a private sandbox by fixed
//      rules, is read by role and in the books, and a second run is stopped.
await journey("business-simulation", "de-DE", async (page) => {
  const shop = shops.simulator;
  await signIn(page, shop, "environments");
  await page
    .getByRole("textbox", { name: "Name der Sandbox" })
    .fill("Journey Simulation");
  await page.getByRole("button", { name: "Sandbox anlegen" }).click();
  await page.getByRole("button", { name: "Änderungen prüfen" }).waitFor();
  const sandbox = await sandboxId(page, shop, "Journey Simulation");
  await page
    .getByRole("banner")
    .getByRole("combobox", { name: "Staging & Veröffentlichungen" })
    .selectOption({ label: "Journey Simulation" });
  await studioNavigation(page, "Shopwissen").click();
  await page.getByRole("button", { name: "Kundensimulator" }).click();
  await page.getByRole("tab", { name: "Ganzes Geschäft" }).click();
  await page.getByLabel("Geschäft", { exact: true }).selectOption("rental");
  for (const role of [
    "Händler (nötig)",
    "Kunde (nötig)",
    "Mitarbeiter",
    "Buchhaltung",
  ])
    assert.ok(await page.getByLabel(role, { exact: true }).isChecked(), role);
  await page.getByLabel("Startwert").fill("7");
  await capture(page, "simulator-business-form");
  await page.getByRole("button", { name: "Simulation starten" }).click();
  await page
    .getByText("Fertig: Niemand hat noch etwas zu tun.")
    .waitFor({ timeout: 120000 });
  const saved = async () =>
    (await api(page, shop, "/api/agent/scenarios", {}, sandbox)).scenarios;
  const [run] = await saved();
  assert.equal(run.kind, "business");
  const report = await api(
    page,
    shop,
    `/api/agent/scenarios/${run.id}`,
    {},
    sandbox,
  );
  const result = report.runs[0].preview.scenario;
  assert.equal(result.seed, 7);
  assert.equal(result.outcome, "completed");
  // The screen shows exactly the steps the shop recorded for the role.
  const own = result.steps.filter((step) => step.role === "customer");
  await page.getByRole("tab", { name: `Kunde (${own.length})` }).click();
  const steps = page.getByRole("list", { name: "Schritte" });
  assert.equal(await steps.locator(":scope > li").count(), own.length);
  await steps.locator("summary").nth(1).click();
  await capture(page, "simulator-business-role");
  const refused = own.find((step) => step.result === "refused");
  await steps
    .getByRole("listitem")
    .filter({ hasText: "Nimmt ein Produkt auf" })
    .getByText(refused.problem.detail)
    .waitFor();
  const paid = new Intl.NumberFormat("de-DE", {
    style: "currency",
    currency: result.currency,
  }).format(result.orders[0].totalMinor / 10 ** result.scale);
  await page
    .getByText(
      `Bestellung 1: ${paid}, alle Pflichten erfüllt`.replace(/\s/g, " "),
    )
    .waitFor();
  await page.getByText("Salden im Hauptbuch").scrollIntoViewIfNeeded();
  await capture(page, "simulator-business-books");
  // A run that has just started can be stopped; what it recorded stays readable.
  await page.getByLabel("Startwert").fill("8");
  await page.getByRole("button", { name: "Simulation starten" }).click();
  await page.getByRole("button", { name: "Anhalten" }).click();
  await page.getByText("Angehalten", { exact: true }).waitFor();
  assert.equal((await saved()).length, 2);
  const orders = await api(page, shop, "/api/merchant/orders");
  assert.equal(
    orders.total ?? orders.elements.length,
    0,
    "The live shop has no order",
  );
});

// 14c. Simulated year: a merchant states assumptions, runs an offer through two weeks of the
//      sandbox's own time, opens a figure and compares the result with a sandbox of one machine.
await journey("simulated-year", "de-DE", async (page) => {
  const shop = shops.years;
  await signIn(page, shop, "environments");
  await page
    .getByRole("banner")
    .getByRole("combobox", { name: "Staging & Veröffentlichungen" })
    .selectOption({ label: "Sechs Maschinen" });
  const sandbox = await sandboxId(page, shop, "Sechs Maschinen");
  await studioNavigation(page, "Shopwissen").click();
  await page.getByRole("button", { name: "Kundensimulator" }).click();
  await page.getByRole("tab", { name: "Ein Jahr" }).click();
  await page.getByLabel("Titel").fill("Zwei Wochen");
  await page.getByLabel("Erster Tag").fill("2031-01-06");
  await page.getByLabel("Tage", { exact: true }).fill("14");
  await page.getByLabel("Startwert").fill("7");
  for (const [name, value] of [
    ["Kunden", 6],
    ["Buchungen je Kunde", 2],
    ["Dauer einer Buchung im Mittel", 7],
    ["Vorlauf der Buchung im Mittel", 4],
  ])
    for (const column of ["Niedrig", "Wert"])
      await page
        .getByLabel(`${name}: ${column}`, { exact: true })
        .fill(String(value));
  await capture(page, "simulated-year-assumptions");
  await page.getByRole("button", { name: "Jahr starten" }).click();
  await page
    .getByText("Berechnet aus den Aufzeichnungen des Shops")
    .waitFor({ timeout: 300000 });
  await page.getByText("Startwert 7, Variante").waitFor();
  const [run] = (await api(page, shop, "/api/agent/scenarios", {}, sandbox))
    .scenarios;
  assert.equal(run.kind, "year");
  const behind = await api(
    page,
    shop,
    `/api/agent/scenario-years/${run.id}/evidence?figure=ordered`,
    {},
    sandbox,
  );
  const ordered = page.getByRole("row", { name: /^Bestellungen / });
  assert.equal(
    await ordered.getByRole("cell").first().innerText(),
    String(behind.total),
  );
  // The figure opens exactly the bookings it was counted from.
  await ordered.getByRole("button").click();
  const records = page
    .getByRole("heading", { name: "Aufzeichnungen hinter „Bestellungen“" })
    .locator("xpath=ancestor::section[1]")
    .locator("ol > li");
  await records.first().waitFor();
  assert.equal(await records.count(), behind.total);
  await capture(page, "simulated-year-records");
  // The same customers came to the sandbox with one machine; there the shop had to refuse more of them.
  await page
    .getByLabel("Frühere Jahre")
    .last()
    .selectOption({ label: "Eine Maschine · Ein Monat" });
  await page.getByText(/In beide kamen dieselben Kunden\./).waitFor();
  const refused = page
    .getByRole("row", { name: /^Abgelehnt, weil nichts verfügbar war/ })
    .last();
  assert.match(await refused.getByRole("cell").last().innerText(), /^\+\d+$/);
  await refused.scrollIntoViewIfNeeded();
  await capture(page, "simulated-year-comparison");
  const orders = await api(page, shop, "/api/merchant/orders");
  assert.equal(
    orders.total ?? orders.elements.length,
    0,
    "The live shop has no order",
  );
});

// 15. Onboarding: the AI proposes a fictional sample catalogue (local model fixture),
//     the merchant reviews it and creates it in a private sandbox, never live.
await journey("ai-sample-catalogue", "de-DE", async (page) => {
  const shop = shops.catalogai;
  await signIn(page, shop);
  await page.getByRole("button", { name: "Los geht’s" }).click();
  await page.getByRole("button", { name: /^2 Deine ersten Produkte/ }).click();
  await page
    .getByRole("button", { name: "Produkte mit KI vorbereiten" })
    .click();
  const assistant = page.getByRole("complementary", { name: "Frag Veyndo" });
  await assistant.getByText("Quellen hinzufügen").click();
  await assistant
    .getByRole("button", { name: "Beispielprodukte beschreiben" })
    .click();
  const intake = page.getByRole("dialog", { name: "Sortiment aufbauen" });
  await intake
    .getByRole("button", { name: "Sandbox für Produkte anlegen" })
    .click();
  await intake
    .getByRole("textbox", { name: "Welche Produkte möchtest du ausprobieren?" })
    .fill("Leichte Sommermode: ein Leinenhemd und ein Strohhut");
  await intake
    .getByRole("spinbutton", { name: /Anzahl der Produkte/ })
    .fill("2");
  await intake
    .getByRole("button", { name: "Produktvorschau vorbereiten" })
    .click();
  await intake
    .getByRole("heading", { name: "Produkte prüfen und bearbeiten" })
    .waitFor();
  const drafts = intake.getByRole("textbox", { name: "Produktname" });
  assert.deepEqual(await drafts.evaluateAll((all) => all.map((e) => e.value)), [
    "Leinenhemd Sommer",
    "Strohhut Riviera",
  ]);
  await intake
    .getByRole("spinbutton", { name: "Geprüfter Steuersatz (%)" })
    .fill("19");
  await intake
    .getByRole("button", { name: "Auswahl in Sandbox anlegen · 2" })
    .click();
  await intake
    .getByRole("heading", {
      name: "Deine Produkte sind bereit zum Weiterarbeiten",
    })
    .waitFor();
  const sandbox = await sandboxId(page, shop, "Sortiment aufbauen");
  for (const name of ["Leinenhemd Sommer", "Strohhut Riviera"]) {
    const [staged] = await findProducts(page, shop, name, sandbox);
    assert.ok(staged, `${name} in the sandbox`);
    const product = await api(
      page,
      shop,
      `/api/merchant/products/${staged.id}`,
      {},
      sandbox,
    );
    assert.equal(product.extra.demo, true, "Marked as sample data");
    assert.deepEqual(
      await findProducts(page, shop, name),
      [],
      `${name} not live`,
    );
  }
});

// 15b. A need ends with a verdict: its next step opens the installation review, or builds a version for App Studio.
await journey("need-verdict", "de-DE", async (page) => {
  const shop = shops.needs;
  await api(page, shop, "/api/environments", {
    method: "POST",
    data: { name: "Werkstatt" },
  });
  await signIn(page, shop, "assistant");
  const ask = async (need, kind) => {
    await page
      .getByPlaceholder("Frage zu deinem Shop oder beschreibe eine Änderung …")
      .fill(need);
    await page.getByRole("button", { name: "Senden" }).click();
    const card = page.locator(`[data-verdict="${kind}"]`);
    await card.waitFor();
    return card;
  };
  const install = await ask(
    "Käufer sollen einen Gravurtext eingeben",
    "install",
  );
  await install.getByText("App installieren", { exact: true }).waitFor();
  await install.getByText("Die App fragt Käufer nach einem Text.").waitFor();
  await install.locator('[data-entry="app.engraving"]').waitFor();
  await install.getByText(/2 Modellaufrufe/).waitFor();
  await install
    .getByRole("button", { name: "Installation von engraving prüfen" })
    .click();
  const review = page.getByRole("dialog", {
    name: "App-Berechtigungen prüfen",
  });
  await review
    .getByRole("heading", { name: "Bereit zur Installation" })
    .waitFor();
  await openArea(page, shop, "assistant");
  const build = await ask(
    "Die Packstation braucht eine Checkliste für Geschenkbestellungen",
    "build",
  );
  await build.getByText("Bestellungen haben keine Checkliste.").waitFor();
  await build.scrollIntoViewIfNeeded();
  await capture(page, "need-verdict");
  await build
    .getByRole("combobox", { name: "Private Arbeitsumgebung" })
    .selectOption({ label: "Werkstatt" });
  await build
    .getByRole("button", {
      name: "gift_station in einer privaten Arbeitsumgebung bauen",
    })
    .click();
  await page.locator('[data-development="build"]').waitFor();
  await capture(page, "need-development");
  await page.getByRole("button", { name: "Im App Studio prüfen" }).click();
  await page
    .getByRole("heading", { name: "Geschenk-Checkliste" })
    .first()
    .waitFor();
  await page.getByText(/gift_station · 0\.1\.0/).waitFor();
  const { builds } = await api(page, shop, "/api/developer");
  assert.equal(builds.length, 1, JSON.stringify(builds.map((b) => b.app)));
  assert.equal(builds[0].state, "draft", "Nothing is staged by the run");
});

// 15c. A version one shop offers after a look at every field: the other shop is told to reuse it, takes the same version
//      over, releases it after its own reviews and reads the notice once the first shop withdraws it.
await journey("shared-capability", "de-DE", async (page) => {
  const { sharing, reusing } = shops;
  const openShared = async (at) => {
    await at.getByRole("button", { name: "Geteilt", exact: true }).click();
    await at
      .getByRole("heading", { name: "Zwischen Shops geteilt", level: 1 })
      .waitFor();
  };
  await signIn(page, sharing, "developers");
  await openShared(page);
  const chooseVersion = async (version) => {
    const source = page.getByRole("combobox", { name: "Anzubietende Version" });
    await source.locator("option").nth(1).waitFor({ state: "attached" });
    await source.selectOption({
      label: `App: Geschenk-Checkliste (packing_station ${version})`,
    });
    await page
      .getByRole("textbox", { name: "Name, den andere Shops sehen" })
      .fill("Werkstatt Nord");
    await page.getByRole("combobox", { name: "Lizenz" }).fill("MIT");
    await page
      .getByRole("button", { name: "Zeigen, was den Shop verlassen würde" })
      .click();
  };
  const offer = page.getByRole("button", {
    name: "Den anderen Shops anbieten",
  });
  // The first version holds a credential: it is named with its place and has no way out.
  await chooseVersion("1.0.0");
  const secret = page.getByRole("group", {
    name: "Sieht wie ein Zugangsgeheimnis aus",
  });
  await secret.getByText("/entities/0/label/de").waitFor();
  await secret.getByText(/Darf nicht gehen/).waitFor();
  assert.equal(await secret.getByRole("combobox").count(), 0);
  assert.ok(await offer.isDisabled());
  await capture(page, "shared-capability-held");
  // The next version has none. The owner sees every field with its value and passes the reviews.
  await chooseVersion("1.0.1");
  const leaving = page.getByLabel(/^Felder, die den Shop verlassen \(\d+\)$/);
  await leaving.locator('[data-leaving="/card/publisher"]').waitFor();
  await page.waitForFunction(
    () =>
      !document.querySelector(
        '[role="group"][aria-label="Sieht wie ein Zugangsgeheimnis aus"]',
      ),
  );
  assert.match(
    await leaving.locator('[data-leaving="/entities/0/label"]').innerText(),
    /Geschenk-Checkliste/,
  );
  // Four sentences of the app wait for the owner's word.
  await page
    .getByRole("group", { name: "Freier Text" })
    .getByRole("button", { name: "Diese 4 gelesen; alle dürfen gehen" })
    .click();
  await page.getByText("Jede Stelle hat eine Entscheidung.").waitFor();
  assert.ok(await offer.isDisabled(), "An offer needs its reviews");
  await passReviews(
    page
      .locator(".vy-card")
      .filter({
        has: page.getByRole("heading", {
          name: "Prüfungen vor der Veröffentlichung",
        }),
      })
      .last(),
  );
  assert.ok(await offer.isDisabled(), "An offer needs the owner's word");
  await page.getByRole("checkbox", { name: /^Ich habe jedes Feld/ }).check();
  await capture(page, "shared-capability-offer");
  await offer.click();
  await page.getByText(/^Die Version ist angeboten\./).waitFor();
  const { offers } = await api(page, sharing, "/api/shared-capabilities");
  assert.equal(offers.length, 1);
  assert.equal(offers[0].digest, sharing.build.digest);

  // The other shop describes its need in the chat; the offer is in the index as soon as its worker wrote it.
  const context = await browser.newContext({ locale: "de-DE" });
  const other = await context.newPage();
  other.setDefaultTimeout(20000);
  try {
    const need = "Am Packtisch fehlt eine Checkliste für Geschenke";
    await eventually(
      other,
      () =>
        api(
          other,
          reusing,
          `/api/apps/system-index?need=${encodeURIComponent(need)}`,
        ),
      (index) => index.shared.length === 1,
      "The offer is found",
    );
    await signIn(other, reusing, "assistant");
    await other
      .getByPlaceholder("Frage zu deinem Shop oder beschreibe eine Änderung …")
      .fill(need);
    await other.getByRole("button", { name: "Senden" }).click();
    const card = other.locator('[data-verdict="reuse"]');
    await card.getByText("Von einem anderen Shop übernehmen").waitFor();
    await card.getByText("Geschenk-Checkliste").waitFor();
    await capture(other, "shared-capability-verdict");
    await card
      .getByRole("button", {
        name: "Angebot ansehen und eine private Kopie übernehmen",
      })
      .click();
    await other
      .getByRole("heading", { name: "Geschenk-Checkliste", level: 2 })
      .waitFor();
    await other.getByText("von Werkstatt Nord").first().waitFor();
    assert.equal(
      (await other.locator("main").innerText()).includes(sharing.id),
      false,
      "The offering shop stays unnamed",
    );
    await capture(other, "shared-capability-take");
    await other.getByRole("button", { name: "Übernehmen" }).click();
    await other.getByText(/^Die Version liegt jetzt als Entwurf/).waitFor();
    await other.getByRole("button", { name: "Version öffnen" }).first().click();
    await other.getByText(/packing_station · 1\.0\.1/).waitFor();
    // From here it is a version like any other: sandbox, five reviews of this shop, release.
    await installInSandbox(other);
    await reviewVersion(other);
    await releaseApp(other);
    const live = await installedApp(other, reusing, "packing_station");
    assert.equal(live.version, "1.0.1");
    const { builds } = await api(other, reusing, "/api/developer");
    assert.deepEqual(
      builds.map((build) => [build.digest, build.origin]),
      [[sharing.build.digest, "shared"]],
    );

    // The first shop withdraws its version. The copy keeps working and says so.
    await page.reload();
    await openShared(page);
    await page.getByRole("button", { name: "Zurückziehen" }).click();
    const ending = page.getByRole("dialog", {
      name: "Diese Version zurückziehen?",
    });
    await ending.getByRole("button", { name: "Zurückziehen" }).click();
    await page.getByText("Zurückgezogen", { exact: true }).waitFor();
    await openArea(other, reusing, "apps");
    await other.getByText("Geschenk-Checkliste").first().click();
    await other
      .getByText(/^Der anbietende Shop hat diese Version zurückgezogen/)
      .waitFor();
    await capture(other, "shared-capability-withdrawn");
    assert.ok((await installedApp(other, reusing, "packing_station")).active);
    const gone = await api(
      other,
      reusing,
      `/api/apps/system-index?need=${encodeURIComponent(need)}`,
    );
    assert.deepEqual(gone.shared, []);
  } catch (error) {
    await other
      .screenshot({
        path: path.join(screens, "shared-capability-other.png"),
        fullPage: true,
      })
      .catch(() => {});
    throw error;
  } finally {
    await context.close();
  }
});

// 16. Operator: the platform AI settings save with hosted providers disabled; the
//     default provider stays active and must be usable (needs operator console #524).
await journey("operator-platform-ai", "de-DE", async (page) => {
  const operator = shops.operator;
  await page.goto(`${base}/#platform`);
  await page.getByRole("textbox", { name: "E-Mail" }).fill(operator.email);
  await page.getByRole("textbox", { name: "Passwort" }).fill(operator.password);
  await page.getByRole("button", { name: "Anmelden" }).click();
  await page
    .getByRole("navigation", { name: "Veyndo Plattform" })
    .getByRole("button", { name: "KI-Anbieter" })
    .click();
  const providers = page.getByRole("region", { name: "Anbieter" });
  const provider = (name) =>
    providers
      .locator("section")
      .filter({ has: page.getByRole("heading", { name, level: 3 }) });
  // The default provider cannot be switched off; the others can.
  assert.ok(
    await provider("Ollama")
      .getByRole("switch", { name: "Aktiv" })
      .isDisabled(),
    "The default provider stays active",
  );
  await provider("OpenAI").getByRole("switch", { name: "Aktiv" }).click();
  await provider("Claude").getByRole("switch", { name: "Aktiv" }).click();
  await page.getByRole("button", { name: "Konfiguration speichern" }).click();
  const saved = await eventually(
    page,
    () => api(page, operator, "/api/platform/ai"),
    (value) => value.settings.providers.openai.enabled === false,
    "Disabled providers were never saved",
  );
  assert.equal(saved.settings.providers.anthropic.enabled, false);
  assert.equal(saved.settings.defaultProvider, "ollama");
  // A default provider without a key is refused in the dialog and never saved.
  await provider("Claude").getByRole("switch", { name: "Aktiv" }).click();
  await page
    .getByRole("combobox", { name: "Standardanbieter" })
    .selectOption({ label: "Claude" });
  await page.getByRole("button", { name: "Konfiguration speichern" }).click();
  await provider("Claude")
    .getByText("Claude ist Standard, hat aber keinen API-Schlüssel.", {
      exact: false,
    })
    .waitFor();
  const unchanged = await api(page, operator, "/api/platform/ai");
  assert.equal(unchanged.revision, saved.revision);
  assert.equal(unchanged.settings.defaultProvider, "ollama");
});

// 17. Operator operations: the platform overview lists the shop with its status light, a
//     targeted cache purge needs the typed shop ID and a reason, and the protocol records it.
await journey("operator-operations", "de-DE", async (page) => {
  const operator = shops.operator;
  const target = shops.operations;
  await page.goto(`${base}/#platform`);
  await page.getByRole("textbox", { name: "E-Mail" }).fill(operator.email);
  await page.getByRole("textbox", { name: "Passwort" }).fill(operator.password);
  await page.getByRole("button", { name: "Anmelden" }).click();
  const nav = page.getByRole("navigation", { name: "Veyndo Plattform" });
  await nav.getByRole("button", { name: "Plattform", exact: true }).click();
  const table = page.getByTestId("operations-table");
  await table.waitFor();
  await capture(page, "operator-overview");
  for (const [view, test] of [
    ["Leistung", "route-table"],
    ["Kapazität", "capacity-stats"],
    ["Qualität", "quality-deployed"],
  ]) {
    await nav.getByRole("button", { name: view, exact: true }).click();
    await page.getByTestId(test).waitFor();
    await capture(page, `operator-${test}`);
  }
  await nav.getByRole("button", { name: "Plattform", exact: true }).click();
  await page
    .getByTestId("operations-table")
    .getByRole("button", { name: new RegExp(target.id) })
    .click();
  await page.getByTestId("shop-plans").waitFor();
  await capture(page, "operator-shop-controls");
  await page.getByTestId("purge-scope").selectOption("lists");
  await page.getByTestId("purge").click();
  const dialog = page.getByRole("dialog");
  const confirm = dialog.getByTestId("confirm-action");
  assert.ok(
    await confirm.isDisabled(),
    "Purge waits for the reason and the shop ID",
  );
  await dialog
    .getByRole("textbox", { name: /Grund/ })
    .fill("Journey: stale listing");
  await dialog
    .getByRole("textbox", { name: new RegExp(`Shop-ID ${target.id}`) })
    .fill(target.id);
  await capture(page, "operator-purge-confirm");
  await confirm.click();
  await page
    .getByText("Auf allen Instanzen geleert und protokolliert.")
    .waitFor();
  const audit = await api(
    page,
    operator,
    `/api/platform/audit?action=cache.&shop=${target.id}`,
  );
  assert.equal(audit.elements[0].details.scope, "lists");
  assert.equal(audit.elements[0].details.reason, "Journey: stale listing");
  await page.getByRole("button", { name: "Zurück" }).click();
  await nav.getByRole("button", { name: "Aktivität" }).click();
  await page
    .getByTestId("protocol-table")
    .getByText("Cache geleert")
    .first()
    .waitFor();
  await capture(page, "operator-protocol");
});

// 18. Merchant shop health: the shop's own requests, limits and warnings, read from the API.
await journey("merchant-shop-health", "de-DE", async (page) => {
  const shop = shops.operations;
  await signIn(page, shop, "shopHealth");
  await page.getByRole("heading", { name: "Shop-Zustand", level: 1 }).waitFor();
  await page.getByTestId("shop-health-warnings").waitFor();
  await capture(page, "merchant-shop-health");
  const health = await api(page, shop, "/api/merchant/health");
  await page
    .getByText(
      `${health.ai.usedToday} von ${health.ai.dailyLimit.toLocaleString("de-DE")} (UTC-Tag)`,
    )
    .waitFor();
});

// 19. Import centre: an NDJSON file is uploaded, validated and its valid row published after
//     confirmation; the rejected row stays in the error report.
await journey("import-centre", "de-DE", async (page) => {
  const shop = shops.imports;
  const bag = await api(page, shop, "/api/merchant/products/bag");
  const valid = structuredClone(bag);
  valid.id = "journey-import-1";
  valid.revision = 0;
  valid.catalog.productNumber = "JOURNEY-IMPORT-1";
  valid.catalog.parentId = null;
  valid.catalog.options = {};
  const duplicate = { ...structuredClone(valid), id: "journey-import-2" };
  await signIn(page, shop, "imports");
  await page.getByRole("heading", { name: "Importcenter", level: 1 }).waitFor();
  await page.getByTestId("import-file").setInputFiles({
    name: "journey.ndjson",
    mimeType: "application/x-ndjson",
    buffer: Buffer.from(
      [valid, duplicate].map((row) => JSON.stringify(row)).join("\n"),
    ),
  });
  await page.getByRole("button", { name: "Hochladen" }).click();
  await page
    .getByText("Bereit zur Veröffentlichung")
    .waitFor({ timeout: 60000 });
  await page.getByTestId("import-errors").waitFor();
  await capture(page, "import-centre-prepared");
  await page.getByTestId("import-publish").click();
  await page.getByTestId("import-confirm").click();
  await page
    .getByText("Veröffentlicht", { exact: true })
    .waitFor({ timeout: 60000 });
  const product = await api(
    page,
    shop,
    "/api/merchant/products/journey-import-1",
  );
  assert.equal(product.catalog.productNumber, "JOURNEY-IMPORT-1");
  const jobs = await api(page, shop, "/api/merchant/catalog-imports");
  assert.equal(jobs.elements[0].rows.published, 1);
  assert.equal(jobs.elements[0].rows.invalid, 1);
});

// 20. Category tree: dragging a category onto another moves it inside; the API confirms the parent.
await journey("category-tree-drag", "de-DE", async (page) => {
  const shop = shops.tree;
  const create = async (name) =>
    (
      await api(page, shop, "/api/merchant/categories", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        data: {
          revision: null,
          parentId: "catalog-root",
          position: 0,
          data: {
            active: true,
            visible: true,
            type: "page",
            translations: { en: { name, description: null, slug: null } },
          },
        },
      })
    ).id;
  const moved = await create("Ziehen Quelle");
  const into = await create("Ziehen Ziel");
  // At 720 px the tree's rows sit under the fixed status bar; both new categories share position 0,
  // so their order varies and a drag could land on the root row instead.
  await page.setViewportSize({ width: 1280, height: 1200 });
  await signIn(page, shop, "productData");
  await page.getByRole("tab", { name: "Kategorien" }).click();
  const tree = page.getByRole("tree");
  await tree
    .getByRole("button", { name: "Unterkategorien anzeigen" })
    .first()
    .click();
  const source = tree.locator(`[data-category="${moved}"]`);
  const target = tree.locator(`[data-category="${into}"]`);
  await source.waitFor();
  await source.dragTo(target, { targetPosition: { x: 120, y: 22 } });
  await page.getByText("Kategorie verschoben.").waitFor();
  await capture(page, "category-tree-moved");
  const [category] = (
    await api(page, shop, `/api/merchant/categories?ids=${moved}`, {
      headers: { "Cache-Control": "no-cache" },
    })
  ).elements;
  assert.equal(category.parentId, into);
});

// 21-25. Studio navigation by business model and role, read from the page before and after a reload.
/** The sidebar of a member while the shop runs no business model, by area. */
const defaultNavigation = {
  owner: [
    [
      "Intelligenz",
      [
        "Mein Arbeitsplatz",
        "Unternehmen einrichten",
        "Assistent",
        "Shop heute",
        "Shopwissen",
        "Agentischer Vertrieb",
      ],
    ],
    [
      "Commerce",
      [
        "Produkte",
        "Importcenter",
        "Bestellungen",
        "Agenten-Zahlungen",
        "Geschäftsmodelle",
        "Kunden",
        "Persönliche Agenten",
        "Kasse",
        "Zahlungen",
      ],
    ],
    [
      "Erlebnisse",
      [
        "Shop gestalten",
        "Storyfronts",
        "Verkaufskanäle",
        "Regeln & Flows",
        "Apps",
      ],
    ],
    [
      "Arbeitsbereich",
      [
        "Entwickler",
        "Staging & Veröffentlichungen",
        "Shop-Zustand",
        "Team & Zugang",
        "Mandate & Budgets",
        "Einstellungen",
      ],
    ],
  ],
  viewer: [
    [
      "Intelligenz",
      [
        "Mein Arbeitsplatz",
        "Assistent",
        "Shop heute",
        "Shopwissen",
        "Agentischer Vertrieb",
      ],
    ],
    [
      "Commerce",
      [
        "Produkte",
        "Importcenter",
        "Agenten-Zahlungen",
        "Geschäftsmodelle",
        "Zahlungen",
      ],
    ],
    [
      "Erlebnisse",
      [
        "Shop gestalten",
        "Storyfronts",
        "Verkaufskanäle",
        "Regeln & Flows",
        "Apps",
      ],
    ],
    [
      "Arbeitsbereich",
      ["Staging & Veröffentlichungen", "Shop-Zustand", "Einstellungen"],
    ],
  ],
  clerk: [
    ["Intelligenz", ["Mein Arbeitsplatz", "Shop heute"]],
    [
      "Commerce",
      [
        "Produkte",
        "Importcenter",
        "Bestellungen",
        "Geschäftsmodelle",
        "Kunden",
        "Persönliche Agenten",
      ],
    ],
    ["Erlebnisse", ["Shop gestalten", "Verkaufskanäle"]],
    // `orders.read` includes `overview.read` (components/identity/src/domain/permissions.rs).
    ["Arbeitsbereich", ["Shop-Zustand"]],
  ],
};
/** The visible areas and their entries in page order; app and B2B sections are not areas. */
const readNavigation = (page) =>
  page
    .getByRole("navigation", { name: "Veyndo Studio" })
    .evaluate((nav) =>
      [...nav.querySelectorAll(":scope > div.sidebar-nav-group")].map(
        (group) => [
          group.querySelector(".sidebar-group-label").innerText,
          [...group.querySelectorAll("button > span")].map(
            (entry) => entry.innerText,
          ),
        ],
      ),
    );
/** The business entries first; every other entry stays where the member finds it without a model. */
const withBusiness = (role, business) => [
  ["Dein Geschäft", business],
  ...defaultNavigation[role]
    .map(([area, entries]) => [
      area,
      entries.filter((entry) => !business.includes(entry)),
    ])
    .filter(([, entries]) => entries.length),
];
async function expectNavigation(page, areas, message) {
  // The member's own views stand after the first area; these members have saved none.
  const [first, ...others] = areas;
  const expected = [first, ["Meine Ansichten", ["Alle Ansichten"]], ...others];
  const label = (text) => text.toLocaleLowerCase("de");
  const plain = (areas) =>
    areas.map(([area, entries]) => [label(area), entries]);
  const shown = await eventually(
    page,
    () => readNavigation(page),
    (shown) =>
      shown.length > 0 &&
      shown.some(([area]) => label(area) === "meine ansichten"),
    `${message}: no navigation`,
  );
  assert.deepEqual(plain(shown), plain(expected), message);
}
/** A member signed in within a browser context of their own; a failure keeps a screenshot of their page. */
async function asMember(name, role, steps) {
  const context = await browser.newContext({ locale: "de-DE" });
  const page = await context.newPage();
  page.setDefaultTimeout(20000);
  try {
    await signIn(page, shops[name].members[role]);
    await steps(page);
  } catch (error) {
    await page
      .screenshot({
        path: path.join(screens, `${name}-${role}.png`),
        fullPage: true,
      })
      .catch(() => {});
    throw error;
  } finally {
    await context.close();
  }
}
const objectRows = (page, heading) =>
  page.getByRole("region", { name: heading }).getByRole("row");
/** Checks one business for every role: the same order before and after a reload, then the object view. */
async function businessNavigation(name, business, object) {
  await journey(name, "de-DE", async () => {
    for (const role of ["owner", "viewer", "clerk"])
      await asMember(name, role, async (page) => {
        const expected = withBusiness(role, business[role]);
        await expectNavigation(page, expected, `${name} as ${role}`);
        await page.reload();
        await page.getByRole("button", { name: "Abmelden" }).waitFor();
        await expectNavigation(
          page,
          expected,
          `${name} as ${role} after a reload`,
        );
        if (!business[role].includes(object.entry)) {
          // The address alone does not open what the navigation withholds.
          await page.goto(
            `${base}/?shop=${shops[name].id}&studio=modularCommerce&view=${object.view}#merchant`,
          );
          await page.waitForURL(
            (url) =>
              !url.searchParams.has("view") ||
              url.searchParams.get("view") !== object.view,
          );
          assert.equal(
            await page
              .getByRole("heading", { name: object.entry, level: 1 })
              .count(),
            0,
          );
          return;
        }
        await studioNavigation(page, object.entry).click();
        await page.reload();
        await page
          .getByRole("heading", { name: object.entry, level: 1 })
          .waitFor();
        assert.equal(
          await studioNavigation(page, object.entry).getAttribute(
            "aria-current",
          ),
          "page",
        );
        const row = objectRows(page, object.list).filter({
          hasText: object.record,
        });
        await row.waitFor();
        await object.check?.(row, role);
        await capture(page, `${name}-${role}`);
      });
  });
}

const retail = {
  owner: [
    "Produkte",
    "Bestellungen",
    "Kunden",
    "Importcenter",
    "Verkaufskanäle",
  ],
  viewer: ["Produkte", "Importcenter", "Verkaufskanäle"],
  clerk: [
    "Produkte",
    "Bestellungen",
    "Kunden",
    "Importcenter",
    "Verkaufskanäle",
  ],
};
await journey("nav-retail", "de-DE", async () => {
  // Without an active model every member sees the navigation as it always was.
  for (const role of ["owner", "viewer", "clerk"])
    await asMember("nav-retail", role, (page) =>
      expectNavigation(page, defaultNavigation[role], `no model as ${role}`),
    );
  await asMember("nav-retail", "owner", async (page) => {
    await studioNavigation(page, "Geschäftsmodelle").click();
    const panel = page.getByRole("region", { name: "Aktive Geschäftsmodelle" });
    await panel.getByRole("checkbox", { name: /^Warenverkauf / }).check();
    await panel
      .getByRole("button", { name: "Aktive Modelle speichern" })
      .click();
    await panel.getByText("Aktive Geschäftsmodelle gespeichert.").waitFor();
    // The saved choice reorders the open Studio, without a reload.
    await studioNavigation(page, "Produkte").waitFor();
    await eventually(
      page,
      () => readNavigation(page),
      (areas) => areas[0]?.[1][0] === "Produkte",
      "The navigation follows the saved model",
    );
    await capture(page, "business-models-active");
  });
  const settings = await (async () => {
    const context = await browser.newContext();
    try {
      return await api(
        await context.newPage(),
        shops["nav-retail"],
        "/api/merchant/commerce",
      );
    } finally {
      await context.close();
    }
  })();
  assert.deepEqual(settings.data.activeBusinessModels, [
    { id: "physical-goods", version: "1.0.0" },
  ]);
  for (const role of ["owner", "viewer", "clerk"])
    await asMember("nav-retail", role, async (page) => {
      const expected = withBusiness(role, retail[role]);
      await expectNavigation(page, expected, `nav-retail as ${role}`);
      await page.reload();
      await page.getByRole("button", { name: "Abmelden" }).waitFor();
      await expectNavigation(
        page,
        expected,
        `nav-retail as ${role} after a reload`,
      );
    });
});
const machines = {
  entry: "Verliehen & reserviert",
  view: "reservations",
  list: "Reservierungen",
  record: "Bagger 7",
};
const staff = "Aufgaben im Team";
await businessNavigation(
  "nav-rental",
  {
    owner: [machines.entry, staff, "Bestellungen", "Kunden"],
    viewer: [machines.entry, staff],
    clerk: [machines.entry, staff, "Bestellungen", "Kunden"],
  },
  machines,
);
const meters = {
  entry: "Verbrauch & Rechnungen",
  view: "metering",
  list: "Verbrauch und Rechnungen",
  record: "zähler-4711",
  // Amounts need the payments right, the usage itself does not.
  check: async (row, role) => {
    await row.getByText("150 kWh", { exact: true }).waitFor();
    await row
      .getByText(
        role === "clerk" ? "Für deine Rolle nicht sichtbar" : /^7,50\s€$/,
      )
      .waitFor();
  },
};
await businessNavigation(
  "nav-energy",
  {
    owner: [meters.entry, "Kunden", "Zahlungen"],
    viewer: [meters.entry, "Zahlungen"],
    clerk: [meters.entry, "Kunden"],
  },
  meters,
);
const traders = {
  entry: "Partner & Auszahlungen",
  view: "settlements",
  list: "Partner und Auszahlungen",
  record: "hofladen-nord",
  check: (row) => row.getByText(/^90,00\s€$/).waitFor(),
};
await businessNavigation(
  "nav-marketplace",
  {
    owner: [
      "Produkte",
      traders.entry,
      "Bestellungen",
      "Kunden",
      "Zahlungen",
      "Importcenter",
      "Verkaufskanäle",
    ],
    viewer: [
      "Produkte",
      traders.entry,
      "Zahlungen",
      "Importcenter",
      "Verkaufskanäle",
    ],
    clerk: retail.clerk,
  },
  traders,
);
await businessNavigation(
  "nav-hybrid",
  {
    owner: [
      "Produkte",
      machines.entry,
      meters.entry,
      staff,
      "Bestellungen",
      "Kunden",
      "Zahlungen",
      "Importcenter",
      "Verkaufskanäle",
    ],
    viewer: [
      "Produkte",
      machines.entry,
      meters.entry,
      staff,
      "Zahlungen",
      "Importcenter",
      "Verkaufskanäle",
    ],
    clerk: [
      "Produkte",
      machines.entry,
      meters.entry,
      staff,
      "Bestellungen",
      "Kunden",
      "Importcenter",
      "Verkaufskanäle",
    ],
  },
  meters,
);
// 24b. A sentence becomes a saved view: the draft is checked, shared and opened without a model; a role without a
// right sees the rest of it and what is missing.
await journey("saved-view", "de-DE", async (watcher) => {
  const shop = shops["views"];
  const read = (route) => api(watcher, shop, route);
  const rental = async (machine) =>
    (
      await read(
        `/api/merchant/commerce/records/rentals?query=${shop.rentals[machine]}`,
      )
    ).elements[0];
  const views = (page) => page.getByRole("group", { name: "Meine Ansichten" });
  const table = (page, name) => page.getByRole("region", { name, exact: true });
  const headings = (page) => page.getByRole("columnheader").allTextContents();
  const title = "Heutige Mieten mit Risiko";
  let id;

  await asMember("views", "owner", async (page) => {
    await openArea(page, shop, "savedViews");
    await page
      .getByLabel("Beschreibe, was du sehen willst")
      .fill(shop.sentence);
    await capture(page, "saved-view-sentence");
    await page
      .getByRole("button", { name: "Assistenten um einen Entwurf bitten" })
      .click();
    await page.getByRole("button", { name: "Senden" }).click();
    const draft = table(page, `Entwurf einer Ansicht: ${title}`);
    await draft
      .getByText(/^Schritte neben jedem Eintrag: Übergeben, /)
      .waitFor();
    await draft.scrollIntoViewIfNeeded();
    await capture(page, "saved-view-draft");
    // The answer alone saves nothing.
    assert.deepEqual((await read("/api/studio/views")).elements, []);
    await draft
      .getByRole("button", { name: "Ansicht prüfen und speichern" })
      .click();
    const preview = table(page, "Vorschau");
    await preview.getByRole("row").filter({ hasText: "Bagger 7" }).waitFor();
    assert.equal(await preview.getByText("Kran 2").count(), 0);
    assert.equal(await page.getByLabel("Name").inputValue(), title);
    // The member corrects the draft in the same editor: the reason first, no model column, shared with the clerks.
    const columns = page.getByRole("region", { name: "Spalten" });
    for (const _ of Array(5))
      await columns
        .getByRole("button", { name: /^„Zu beachten“ nach links/ })
        .click();
    await columns.getByLabel("Angebot").uncheck();
    await page
      .getByLabel("Wer sie sieht")
      .selectOption({ label: "Geteilt mit: Sachbearbeitung" });
    await capture(page, "saved-view-editor");
    await page.getByRole("button", { name: "Ansicht speichern" }).click();
    await views(page).getByRole("button", { name: title }).waitFor();
    [{ id }] = (await read("/api/studio/views")).elements;

    // The entry opens the list with the reason and the steps of each record; the step is taken from there.
    await page.reload();
    const asked = [];
    page.on("request", (request) =>
      asked.push(`${request.method()} ${new URL(request.url()).pathname}`),
    );
    await views(page).getByRole("button", { name: title }).click();
    const list = table(page, title);
    const row = list.getByRole("row").filter({ hasText: "Bagger 7" });
    await row.getByText("Überfällig").waitFor();
    assert.deepEqual((await headings(page)).slice(0, 2), [
      "Zu beachten",
      "Was",
    ]);
    await capture(page, "saved-view");
    assert.ok(
      asked.includes(`GET /api/studio/views/${id}`) &&
        !asked.some((one) => one.startsWith("POST /api/agent/")),
      `Opening a view asks no assistant: ${asked.join(", ")}`,
    );
  });

  // The clerk has the same view with the rights of the clerk: the machine and the reason, no step, and why there is none.
  await asMember("views", "clerk", async (page) => {
    await views(page).getByRole("button", { name: title }).click();
    const list = table(page, title);
    await list.getByRole("row").filter({ hasText: "Bagger 7" }).waitFor();
    await page.getByText("Teile dieser Ansicht fehlen").waitFor();
    await page.getByText(/^Schritt Zurücknehmen: /).waitFor();
    assert.ok(!(await headings(page)).includes("Nächste Schritte"));
    assert.equal(
      await list.getByRole("button", { name: /^Zurücknehmen/ }).count(),
      0,
    );
    await capture(page, "saved-view-lost");
    // Without the right to the list nothing of it is left, whatever the browser asks.
    await api(watcher, shop, "/api/workspace/roles/clerk", {
      method: "PUT",
      data: {
        revision: 1,
        data: {
          name: { "en-GB": "Clerk", "de-DE": "Sachbearbeitung" },
          active: true,
          permissions: ["catalog.read"],
        },
      },
    });
    await page.reload();
    await views(page).getByRole("button", { name: title }).click();
    await page.getByText(/^Liste Übergaben und Rückgaben: /).waitFor();
    assert.equal(await page.getByText("Bagger 7").count(), 0);
  });

  await asMember("views", "owner", async (page) => {
    await openArea(page, shop, `savedViews&view=${id}`);
    const list = table(page, title);
    await list
      .getByRole("row")
      .filter({ hasText: "Bagger 7" })
      .getByRole("button", { name: /^Zurücknehmen/ })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Bestätigen" })
      .click();
    await page.getByText(/^Erledigt: Zurücknehmen/).waitFor();
    // What was taken back is no longer at risk, so it leaves the view.
    await eventually(
      page,
      () => list.getByRole("row").filter({ hasText: "Bagger 7" }).count(),
      (count) => count === 0,
      "The returned machine stays in the view",
    );
    assert.equal((await rental("Bagger 7")).state, "returned");
    assert.equal((await rental("Kran 2")).state, "handed_over");
  });
});

// 24c. Mandates: a limit is given, stops a second bill, and rises only after the person saw what changes. Whoever
// administers mandates widens every one but their own.
await journey("mandate-editor", "de-DE", async (watcher) => {
  const shop = shops["mandates"];
  const path = "/api/merchant/commerce/mandates";
  const stored = async (name) =>
    (await api(watcher, shop, path)).elements.find(
      ({ principalId }) => principalId === shop.members[name].user,
    );
  const bill = async (periodKey) => {
    const response = await watcher.request.post(
      `${base}/api/merchant/commerce/metering/rate`,
      {
        headers: {
          Authorization: `Bearer ${shop.members.billing.token}`,
          "x-tenant": shop.id,
        },
        data: { subscriptionId: "Zähler 4711", periodKey },
      },
    );
    return response.status();
  };
  const dialog = (page) => page.getByRole("dialog");
  const term = (page, name) =>
    dialog(page).getByRole("row").filter({ hasText: name });

  await asMember("mandates", "owner", async (page) => {
    await studioNavigation(page, "Mandate & Budgets").click();
    await page.getByRole("button", { name: "Mandat erteilen" }).click();
    await page
      .getByRole("combobox", { name: /^Wer/ })
      .selectOption({ label: "Journey billing" });
    await page.getByRole("textbox", { name: "Grenze insgesamt" }).fill("100");
    await page
      .getByRole("checkbox", { name: "Eine Verbrauchsperiode abrechnen" })
      .check();
    await capture(page, "mandate-form");
    await page.getByRole("button", { name: "Mandat prüfen" }).click();
    await term(page, "Grenze insgesamt").getByText("100,00 €").waitFor();
    assert.equal(await stored("billing"), undefined, "The check saves nothing");
    await dialog(page).getByRole("button", { name: "Speichern" }).click();
    await page.getByRole("heading", { name: "Journey billing" }).waitFor();
    await page
      .getByText("0,00 € von 100,00 € genutzt, 100,00 € frei")
      .waitFor();
    await page.getByText("Noch wurde nichts ausgegeben.").waitFor();
  });
  // Two bills of 60 EUR do not fit under 100 EUR.
  assert.equal(await bill("2026-10"), 200);
  assert.equal(await bill("2026-11"), 403);

  await asMember("mandates", "owner", async (page) => {
    await openArea(page, shop, "mandates");
    await page
      .getByText("60,00 € von 100,00 € genutzt, 40,00 € frei")
      .waitFor();
    await capture(page, "mandates");
    await page.getByRole("button", { name: "Journey billing" }).click();
    const uses = page.getByRole("region", { name: "Wofür es genutzt wurde" });
    await uses.getByText("Eine Verbrauchsperiode abrechnen").waitFor();
    assert.equal(await uses.getByText("60,00 €").count(), 1);
    await page.getByRole("button", { name: "Ändern" }).click();
    await page.getByRole("textbox", { name: "Grenze insgesamt" }).fill("150");
    await page.getByRole("button", { name: "Änderung prüfen" }).click();
    const limit = term(page, "Grenze insgesamt");
    await limit.getByText("100,00 €").waitFor();
    await limit.getByText("150,00 €").waitFor();
    await dialog(page)
      .getByText(
        "Bisher genutzt: 60,00 €. Nach der Änderung sind 90,00 € frei.",
      )
      .waitFor();
    await dialog(page)
      .getByText("Damit kann Journey billing mehr ausgeben als bisher.")
      .waitFor();
    assert.equal(
      await dialog(page).getByRole("rowheader").count(),
      1,
      "Only what changes is compared",
    );
    await capture(page, "mandate-review");
    assert.equal((await stored("billing")).budgetCeilingMinor, 10000);
    await dialog(page).getByRole("button", { name: "Speichern" }).click();
    await page
      .getByText("60,00 € von 150,00 € genutzt, 90,00 € frei")
      .waitFor();
  });
  assert.equal(await bill("2026-11"), 200);
  assert.equal((await stored("billing")).leftMinor, 3000);

  // The colleague in the office may administer mandates, their own only downwards.
  await asMember("mandates", "office", async (page) => {
    await openArea(page, shop, "mandates&view=m-office");
    await page
      .getByText(/^Deine eigenen Rechte beruhen auf diesem Mandat/)
      .waitFor();
    const save = async (limit) => {
      await page.getByRole("textbox", { name: "Grenze insgesamt" }).fill(limit);
      await page.getByRole("button", { name: "Änderung prüfen" }).click();
      await dialog(page).getByRole("button", { name: "Speichern" }).click();
    };
    await page.getByRole("button", { name: "Ändern" }).click();
    await save("500");
    await page
      .getByText(
        "Damit hättest du mehr Rechte als bisher. Eine andere Person muss das speichern.",
      )
      .waitFor();
    await capture(page, "mandate-own");
    assert.equal((await stored("office")).budgetCeilingMinor, 5000);
    await save("20");
    await page.getByText("0,00 € von 20,00 € genutzt, 20,00 € frei").waitFor();
    assert.equal((await stored("office")).budgetCeilingMinor, 2000);
  });
});

// 24d. A usage tariff: base fee with included units, a price for every further unit and a highest amount, entered in the
// currency of the shop in the form of the usage line, published, agreed and billed period by period.
await journey("usage-tariff", "de-DE", async (page) => {
  const shop = shops["usage"];
  const post = (route, data) =>
    api(page, shop, route, { method: "POST", data });
  const model = "strom-haushalt";
  await signIn(page, shop, "modularCommerce");
  const compose = page.getByRole("region", {
    name: "Geschäftsmodelle kombinieren",
  });
  await compose
    .getByRole("checkbox", { name: /^Verbrauchsabrechnung/ })
    .check();
  const tariff = compose.getByRole("group", { name: /^Verbrauchstarif/ });
  for (const [field, value] of [
    ["Gemessene Einheit", "kWh"],
    ["Grundgebühr je Zeitraum", "5"],
    ["Enthaltene Einheiten", "100"],
    ["Preis je weitere Einheit", "0,30"],
    ["Höchstbetrag je Zeitraum (optional)", "40,00"],
  ])
    await tariff.getByLabel(field).fill(value);
  // However long a label is, the fields of one row stand on one line, in every group of the form.
  const common = page.viewportSize();
  await page.setViewportSize({ width: 1440, height: 1000 });
  const groups = await compose.locator(".model-fields").evaluateAll((all) =>
    all.map((group) => {
      const tops = [...group.querySelectorAll("input, select")].map(
        (e) => e.getBoundingClientRect().top,
      );
      return tops.filter((top) =>
        tops.some(
          (other) => Math.abs(top - other) > 1.5 && Math.abs(top - other) < 40,
        ),
      ).length;
    }),
  );
  assert.ok(groups.length > 1);
  assert.deepEqual(groups.filter(Boolean), []);
  await page.setViewportSize(common);
  await compose.getByLabel("Modell-ID").fill(model);
  await compose.getByRole("button", { name: "Erstellen und prüfen" }).click();
  await capture(page, "usage-tariff-form");
  const publishing = page.waitForResponse(
    (response) =>
      response.url().endsWith("/models/compile") &&
      !JSON.parse(response.request().postData()).previewOnly,
  );
  await compose
    .getByRole("button", { name: "Gemeinsames Angebot veröffentlichen" })
    .click();
  const published = await (await publishing).json();

  // The customer's agreement on the published version, and what the meter of the flat reports for three months.
  await post("/api/merchant/commerce/agreements", {
    agreementId: "Wohnung 12",
    modelId: model,
    modelVersion: "1.0.0",
    compiledDigest: published.digest,
    openObligations: 1,
  });
  const months = [
    ["2026-09", "September 2026", 80, "5,00 €"],
    ["2026-10", "Oktober 2026", 160, "23,00 €"],
    ["2026-11", "November 2026", 900, "40,00 €"],
  ];
  for (const [periodKey, , quantity] of months)
    await post("/api/merchant/commerce/metering/record", {
      subscriptionId: "Wohnung 12",
      periodKey,
      meterUnit: "kWh",
      externalEventId: periodKey,
      source: "smart-meter",
      quantity,
    });

  await openArea(page, shop, "modularCommerce&view=metering");
  const list = page.getByRole("region", { name: "Verbrauch und Rechnungen" });
  const row = (month) => list.getByRole("row").filter({ hasText: month });
  for (const [, month, units, amount] of months) {
    await row(month).getByText(`${units} kWh`, { exact: true }).waitFor();
    await row(month).getByText("Noch nicht abgerechnet").waitFor();
    await row(month)
      .getByRole("button", { name: /^Zeitraum abrechnen/ })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Bestätigen" })
      .click();
    await row(month).getByText(amount, { exact: true }).waitFor();
    assert.equal(
      await row(month)
        .getByRole("button", { name: /^Zeitraum/ })
        .count(),
      0,
      "A billed period is closed",
    );
  }
  await capture(page, "usage-tariff-billed");
  const { elements } = await api(
    page,
    shop,
    "/api/merchant/commerce/records/usage",
  );
  assert.deepEqual(
    elements
      .map(({ periodKey, totalUnits, totalMinor, state, model: { id } }) => [
        periodKey,
        totalUnits,
        totalMinor,
        state,
        id,
      ])
      .sort(),
    [
      ["2026-09", 80, 500, "rated", model],
      ["2026-10", 160, 2300, "rated", model],
      ["2026-11", 900, 4000, "rated", model],
    ],
  );
});

// 25. Real records: the dashboard leads to an overdue rental, the member takes it back from the list, the order
// shows that its return is done, and one partner's payout is released while the other stays open.
await journey("business-records", "de-DE", async (watcher) => {
  const shop = shops["records"];
  const read = (route) => api(watcher, shop, `/api/merchant/commerce/${route}`);
  const rental = async () =>
    (await read(`records/rentals?query=${shop.rental}`)).elements[0];
  const shares = async () =>
    Object.fromEntries(
      (await read(`records/splits?order=${shop.order}`)).elements[0].shares.map(
        (share) => [share.partyId, share.released],
      ),
    );
  const number = (await read(`records/rentals?order=${shop.order}`))
    .orderNumbers[shop.order];
  const list = (page, name) => page.getByRole("region", { name, exact: true });
  const machine = `Bagger 7, ${number}`;
  const takeBack = `Zurücknehmen: ${machine}`;

  await asMember("records", "clerk", async (page) => {
    // A member who may only read sees the same machine and no step, and no figure about payouts.
    await openArea(page, shop, "overview");
    await list(page, "Fällige Rückgaben")
      .getByText("1", { exact: true })
      .waitFor();
    await page
      .getByText(
        "Für deine Rolle nicht sichtbar: Fällige Auszahlungen an Partner, Rückzahlungen, die Partner schulden.",
      )
      .waitFor();
    for (const hidden of [
      "Fällige Auszahlungen an Partner",
      "Rückzahlungen, die Partner schulden",
    ])
      assert.equal(await list(page, hidden).count(), 0);
    await list(page, "Fällige Rückgaben")
      .getByRole("button", { name: /^Liste öffnen/ })
      .click();
    await list(page, "Übergaben und Rückgaben")
      .getByRole("row")
      .filter({ hasText: "Bagger 7" })
      .waitFor();
    assert.equal(
      await list(page, "Übergaben und Rückgaben")
        .getByRole("button", { name: takeBack })
        .count(),
      0,
    );
  });
  assert.equal((await rental()).state, "handed_over");

  await asMember("records", "owner", async (page) => {
    await openArea(page, shop, "overview");
    const due = list(page, "Fällige Rückgaben");
    await due.getByText("1 überfällig.").waitFor();
    // The figure counts what the shop owes to others, not its own share of 10 euros.
    await list(page, "Fällige Auszahlungen an Partner")
      .getByText(/^90,00\s€$/)
      .waitFor();
    await capture(page, "business-figures");
    await due.getByRole("button", { name: /^Liste öffnen/ }).click();
    const rentals = list(page, "Übergaben und Rückgaben");
    await rentals.getByText("1 von 1").waitFor();

    // The order names the loan as what is owed now, by whom, on which machine, and offers the same step.
    await rentals
      .getByRole("button", { name: `Bestellung ${number} öffnen` })
      .click();
    const owed = list(page, "Was noch offen ist");
    const loan = owed
      .getByRole("row")
      .filter({ hasText: "Verleihen und zurücknehmen" });
    await loan.getByText("Jetzt fällig").waitFor();
    await loan.getByText("Dein Unternehmen", { exact: true }).waitFor();
    await loan.getByText("Bagger 7 · Übergeben").waitFor();
    await loan
      .getByRole("button", { name: "Zurücknehmen: Bagger 7" })
      .waitFor();
    await capture(page, "business-order-owed");

    await openArea(page, shop, "modularCommerce&view=reservations");
    await rentals.getByText("30 von 31").waitFor();
    await rentals.getByRole("searchbox").fill("Bagger 7");
    await rentals.getByText("1 von 1").waitFor();
    await rentals.getByRole("button", { name: takeBack }).click();
    const dialog = page.getByRole("dialog", { name: takeBack });
    await capture(page, "business-record-step");
    assert.equal((await rental()).state, "handed_over");
    await dialog.getByRole("button", { name: "Bestätigen" }).click();
    await page.getByText(`Erledigt: Zurücknehmen (${machine})`).waitFor();
    await rentals
      .getByRole("row")
      .filter({ hasText: "Bagger 7" })
      .getByText("Zurückgegeben")
      .waitFor();
    assert.equal(
      await rentals.getByRole("button", { name: takeBack }).count(),
      0,
    );
    assert.equal((await rental()).state, "returned");

    await rentals
      .getByRole("button", { name: `Bestellung ${number} öffnen` })
      .click();
    await loan.getByText("Bagger 7 · Zurückgegeben").waitFor();
    await loan.getByRole("button", { name: "Abschließen: Bagger 7" }).click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Bestätigen" })
      .click();
    await owed
      .getByText(
        "Alles, was zu dieser Bestellung vereinbart ist, ist erledigt.",
      )
      .waitFor();
    assert.equal((await rental()).state, "closed");

    await studioNavigation(page, "Partner & Auszahlungen").click();
    const payouts = list(page, "Partner und Auszahlungen");
    await payouts
      .getByRole("button", { name: "Auszahlung freigeben: hofladen-nord" })
      .click();
    assert.deepEqual(await shares(), {
      "hofladen-nord": false,
      marktplatz: false,
    });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Bestätigen" })
      .click();
    await page
      .getByText("Erledigt: Auszahlung freigeben (hofladen-nord)")
      .waitFor();
    await payouts
      .getByRole("listitem")
      .filter({ hasText: "hofladen-nord" })
      .getByText("Freigegeben")
      .waitFor();
    assert.deepEqual(await shares(), {
      "hofladen-nord": true,
      marktplatz: false,
    });
    // Nobody waits for the shop's own share, and it is paid out to nobody.
    await payouts
      .getByRole("listitem")
      .filter({ hasText: "marktplatz" })
      .getByText("Bleibt bei dir")
      .waitFor();
    assert.equal(
      await payouts
        .getByRole("button", { name: /^Auszahlung freigeben/ })
        .count(),
      0,
    );
    await capture(page, "business-payouts");
    await openArea(page, shop, "overview");
    await list(page, "Fällige Auszahlungen an Partner")
      .getByText("0", { exact: true })
      .waitFor();
    await list(page, "Fällige Rückgaben")
      .getByText("0", { exact: true })
      .waitFor();
  });
});
// 26. Offer sections: placed in the designer from the published model, live in its preview, released
//     and bought as a whole by a shopper; Studio then puts the next version on sale.
await journey("offer-sections", "de-DE", async (page) => {
  const shop = shops.offers;
  await signIn(page, shop);
  await page.evaluate(
    ([key, value]) => sessionStorage.setItem(key, value),
    [`veyndo-studio-environment:${shop.id}`, shop.stage],
  );
  await openArea(page, shop, "design");
  await page.getByRole("button", { name: "Seiten & Bereiche" }).click();
  await page.getByRole("button", { name: /^Studiotag/ }).click();
  await page.getByRole("button", { name: "Einführung überspringen" }).click();
  await page.getByRole("button", { name: "Eigenschaften" }).click();
  await page.getByRole("tab", { name: "Bausteine" }).click();
  await page
    .getByRole("button", { name: /^Angebotsbereiche einfügen/ })
    .click();
  const canvas = page.locator(".designer-layout iframe").contentFrame();
  await canvas.getByText("Everyday Ledertasche").waitFor();
  await canvas.getByText("418,00 €").waitFor();
  await canvas
    .getByText("Deine Angebote geben Zugang zu: member_tier")
    .waitFor();
  assert.equal(
    await canvas.getByRole("button", { name: "In den Warenkorb" }).count(),
    0,
    "A preview never sells",
  );
  const placed = await eventually(
    page,
    () =>
      api(
        page,
        shop,
        "/api/apps/site_builder/actions/editor_pages",
        { method: "POST", data: {} },
        shop.stage,
      ),
    ({ elements }) => elements[0].content.blocks.length === 4,
    "The placed sections were never saved",
  );
  assert.deepEqual(
    placed.elements[0].content.blocks.slice(1).map((block) => block.part),
    [
      {
        id: "capacity-slot",
        version: 1,
        config: {
          modelId: "studio-day",
          lineId: "booking-capacity:capacity-slot",
        },
      },
      { id: "offer-bundle", version: 1, config: { modelId: "studio-day" } },
      { id: "entitlement-list", version: 1, config: {} },
    ],
  );

  const { changes } = await api(
    page,
    shop,
    `/api/environments/${shop.stage}/diff`,
  );
  const selections = changes
    .filter(({ key }) => key.includes("site_builder"))
    .map(({ key, digest }) => ({ key, digest }));
  await api(page, shop, `/api/environments/${shop.stage}/release`, {
    method: "POST",
    data: { approve: true, selections },
  });

  await page.goto(`${base}/?shop=${shop.id}#page/studio-day`);
  await declineOptionalTracking(page);
  const offer = page.locator("main article");
  const add = offer.getByRole("button", { name: "In den Warenkorb" });
  await add.click();
  // Nothing is sold without the reservation the offer needs.
  await offer
    .getByRole("status")
    .filter({ hasText: "Bitte wähle zuerst eine Zeit" })
    .waitFor();
  await offer.getByLabel("Start").fill("2027-03-01T09:00");
  await offer.getByLabel("Ende").fill("2027-03-01T17:00");
  await offer.getByText("3 von 3 frei").waitFor();
  await offer.getByRole("button", { name: "Diese Zeit reservieren" }).click();
  await offer.getByText(/ist für dich reserviert/).waitFor();
  const { allocations } = await api(
    page,
    shop,
    "/api/merchant/commerce/capacity/studio-room",
  );
  assert.equal(allocations.length, 1, JSON.stringify(allocations));
  assert.equal(allocations[0].endsAt - allocations[0].startsAt, 8 * 3600);
  await add.click();
  const bag = page.getByRole("dialog", { name: "Zur Kasse" });
  await bag.getByRole("heading", { name: "Deine Bestellung 2" }).waitFor();
  await bag.getByText("418,00 €").first().waitFor();

  // The two parts become one order on one agreement; it takes over exactly the time that was held.
  await guestDetails(bag, "studio-guest@example.test");
  await bag.getByRole("button", { name: "Bestellung prüfen" }).click();
  await bag
    .getByRole("button", { name: /^Zahlungspflichtig bestellen · 418,00 €/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const held = await api(
    page,
    shop,
    "/api/merchant/commerce/capacity/studio-room",
  );
  assert.equal(held.allocations.length, 1, JSON.stringify(held));
  assert.equal(held.allocations[0].id, allocations[0].id);
  const { orderId } = held.allocations[0];
  const agreed = await api(
    page,
    shop,
    `/api/merchant/orders/${orderId}/projection`,
  );
  assert.equal(agreed.agreement.modelLockId, "studio-day@1.0.0");
  assert.deepEqual(agreed.obligations.map(([, one]) => one.nodeKey).sort(), [
    "booking-capacity:capacity-slot",
    "membership-access:member-tier-access",
  ]);
  const rights = await api(
    page,
    shop,
    `/api/merchant/commerce/records/entitlements?order=${orderId}`,
  );
  assert.deepEqual(
    rights.elements.map((right) => [right.subjectId, right.state]),
    [["orders:entitlement:member_tier", "active"]],
  );

  // Studio puts the next version on sale in the shop itself; the agreement above keeps the first one.
  await page.evaluate(
    (key) => sessionStorage.removeItem(key),
    `veyndo-studio-environment:${shop.id}`,
  );
  await openArea(page, shop, "modularCommerce");
  const offers = page.getByRole("region", { name: "Angebote", exact: true });
  // With one version of price and terms there is nothing to count.
  await offers.getByRole("listitem", { name: /^offer:studio-day@/ }).waitFor();
  assert.equal(await offers.getByText(/Version 1 von/).count(), 0);
  await offers
    .getByRole("button", { name: /^Name, Preis oder Bedingungen ändern/ })
    .click();
  await offers.getByLabel(/^Zugang in Tagen/).fill("30");
  await offers
    .getByRole("button", { name: "Version 2 veröffentlichen" })
    .click();
  await offers.getByText("Version 2 von 2").waitFor();
  await offers.getByText(/30 Tage Zugang/).waitFor();
  await offers.scrollIntoViewIfNeeded();
  await capture(page, "business-offers");
  const { models } = await api(page, shop, "/store-api/commerce/models");
  assert.equal(models.find(({ id }) => id === "studio-day").offer.version, 2);
  const kept = await api(
    page,
    shop,
    `/api/merchant/orders/${orderId}/projection`,
  );
  assert.deepEqual(kept.agreement, agreed.agreement);

  // Only the products price this offer, so the server makes no quote for it: the page sells it and offers no step that would be refused.
  await page.goto("about:blank");
  await page.goto(`${base}/?shop=${shop.id}#commerce-flow/studio-day`);
  await page
    .getByRole("main")
    .getByRole("button", { name: "In den Warenkorb" })
    .waitFor();
  await page.waitForLoadState("networkidle");
  assert.equal(
    await page.getByRole("button", { name: "Angebot anfordern" }).count(),
    0,
  );
});

// 27. A flow built in the Flow Builder: it starts with a fulfilled obligation and asks which one is still open; an
//     order runs it once while the delivery is open. A customer group in it gets a name with a value in this shop.
await journey("flow-on-open-obligation", "de-DE", async (page) => {
  const shop = shops["flows"];
  const definitions = () => api(page, shop, "/api/automation");
  const stored = async () =>
    (await definitions()).flows.find((flow) => flow.id === "unterwegs");
  const runs = async () =>
    (await api(page, shop, "/api/automation/executions")).jobs.filter(
      (job) => job.flow === "unterwegs",
    );
  const order = await storeOrder(page, shop, "coat");
  const move = async (kind, state) => {
    const { revision } = await api(
      page,
      shop,
      `/api/merchant/orders/${order.id}`,
    );
    await api(page, shop, `/api/merchant/orders/${order.id}/transition`, {
      method: "POST",
      data: { kind, state, revision, requestKey: crypto.randomUUID() },
    });
  };
  // What the order fulfilled at checkout is told before the flow exists.
  await eventually(
    page,
    async () =>
      (await api(page, shop, "/api/automation/executions")).jobs.some(
        (job) => job.state === "completed",
      ),
    Boolean,
    "The first events of the order never arrived",
  );

  await signIn(page, shop, "automation");
  await page
    .getByRole("button", { name: "Ereignis-Flows", exact: true })
    .click();
  await page.getByRole("button", { name: "+ Neu anlegen" }).click();
  await page.getByRole("textbox", { name: "Referenz" }).fill("unterwegs");
  await page.getByRole("textbox", { name: "Titel" }).fill("Ware unterwegs");
  await page
    .getByRole("combobox", { name: "Wenn das passiert" })
    .selectOption({ label: "Verpflichtung erfüllt" });
  const fields = page.getByRole("combobox", { name: "Feld", exact: true });
  await fields.first().selectOption({ label: "Shop- / Kundenfeld" });
  await fields.nth(1).selectOption({ label: "Offene Verpflichtung" });
  await page
    .getByRole("combobox", { name: "Wert", exact: true })
    .selectOption({ label: "Zustellung bestätigen" });
  await page
    .getByRole("textbox", { name: "Anweisung" })
    .fill("Zustellung im Blick behalten");
  await capture(page, "flow-open-obligation");
  await page.getByRole("button", { name: "Konfiguration speichern" }).click();
  const saved = await eventually(
    page,
    stored,
    Boolean,
    "The flow was never saved",
  );
  assert.equal(saved.data.event, "obligation.satisfied");
  assert.deepEqual(saved.data.condition, {
    type: "contextField",
    field: "obligation.openSteps",
    operator: "contains",
    value: "veyndo:attest:delivery",
  });

  // Paid and shipped are fulfilled one after the other, and the delivery is still open both times.
  const completed = (count) =>
    eventually(
      page,
      runs,
      (jobs) =>
        jobs.length === count && jobs.every((job) => job.state === "completed"),
      `The flow did not run ${count} times while the delivery was open`,
    );
  await move("payment", "paid");
  await completed(1);
  await move("delivery", "shipped");
  await completed(2);
  await page
    .getByRole("article")
    .filter({ hasText: "unterwegs" })
    .getByText("Zustellung im Blick behalten")
    .first()
    .waitFor();
  await move("delivery", "delivered");
  await eventually(
    page,
    () =>
      api(page, shop, `/api/merchant/commerce/orders/${order.id}/obligations`),
    (owed) => owed.obligations.every((one) => one.state === "satisfied"),
    "The delivery stayed open",
  );
  await page.waitForTimeout(2000);
  assert.equal((await runs()).length, 2, "Nothing was open any more");

  // A customer group belongs to this shop: the flow names it, and its value stands below the definition.
  await fields.first().selectOption({ label: "Kundengruppe" });
  const value = page.getByRole("textbox", { name: "Wert", exact: true });
  await value.fill("business");
  await value.press("Enter");
  await page.getByRole("button", { name: "Konfiguration speichern" }).click();
  await page.getByRole("button", { name: "group_business ×" }).waitFor();
  const group = page
    .getByRole("region", { name: "Werte in diesem Shop" })
    .getByRole("textbox", { name: "group_business · Kundengruppe" });
  await eventually(
    page,
    () => group.inputValue(),
    (text) => text === "business",
    "The value of the shop is not shown",
  );
  await capture(page, "flow-shop-values");
  await group.fill("wholesale");
  await page
    .getByRole("button", { name: "Wert von group_business speichern" })
    .click();
  await eventually(
    page,
    async () => (await definitions()).inputs,
    (inputs) => inputs[0]?.data.value === "wholesale",
    "The value of the shop was never saved",
  );
  assert.deepEqual((await stored()).data.condition.values, [
    "input:customerGroup:group_business",
  ]);
});

const euro = (amount) =>
  new Intl.NumberFormat("de-DE", { style: "currency", currency: "EUR" }).format(
    amount,
  );
/** What the shop asks for the products of an offer, as PostgreSQL holds it. */
const priceOf = (shop, products) =>
  euro(
    stored(
      shop,
      `SELECT sum(price_decimal) FROM products WHERE tenant=:'shop' AND id IN (${products.map((id) => `'${id}'`).join(",")});`,
    )[0][0],
  );
/** The free rooms of a window, as PostgreSQL holds them: what the busiest moment of the window leaves of the pool. */
const freeRooms = (shop, window) => {
  const [[total, taken]] = stored(
    shop,
    `WITH held AS (SELECT greatest(starts_at, ${window.start}) AS begins, ends_at, quantity FROM capacity_allocations
        WHERE tenant=:'shop' AND resource_key='studio-room' AND state<>'released' AND starts_at<${window.end} AND ends_at>${window.start})
      SELECT total_capacity, coalesce((SELECT max((SELECT sum(b.quantity) FROM held b WHERE b.begins<=a.begins AND b.ends_at>a.begins)) FROM held a),0)
      FROM capacity_pools WHERE tenant=:'shop' AND resource_key='studio-room';`,
  );
  return `${total - taken} von ${total} frei`;
};
/** Fills the window a shopper asks for and returns it in seconds. */
async function chooseWindow(page, part, start, end) {
  await part.getByLabel("Start").fill(start);
  await part.getByLabel("Ende").fill(end);
  const seconds = (moment) =>
    page.evaluate((value) => Date.parse(value) / 1000, moment);
  return { start: await seconds(start), end: await seconds(end) };
}

// 28. The four offer parts on a live page: price, window, right and usage on the screen are the ones PostgreSQL holds,
//     before and after the signed-in buyer reserves, orders and uses the offer.
await journey("offer-values", "de-DE", async (page) => {
  const shop = shops.metered;
  const open = async () => {
    await page.goto("about:blank");
    await page.goto(`${base}/?shop=${shop.id}#page/studio-day`);
    return page.locator("main article");
  };
  let offer = await open();
  await declineOptionalTracking(page);
  const price = priceOf(shop, ["bag", "coat", "shirt"]);
  await offer.getByText(price).first().waitFor();
  // A visitor reads that rights and usage need an account, not that there are none.
  assert.equal(
    await offer
      .getByRole("status")
      .filter({ hasText: /[Mm]elde dich an/ })
      .count(),
    2,
  );

  await page.getByRole("button", { name: "Mein Konto" }).click();
  await page.getByRole("textbox", { name: "E-Mail" }).fill(shop.customer.email);
  await page
    .getByLabel("Passwort", { exact: true })
    .fill(shop.customer.password);
  await page.locator("form").getByRole("button", { name: "Anmelden" }).click();
  await page
    .getByRole("heading", { name: /Record/ })
    .first()
    .waitFor();

  offer = await open();
  const window = await chooseWindow(
    page,
    offer,
    "2027-04-05T09:00",
    "2027-04-05T17:00",
  );
  await offer.getByText(freeRooms(shop, window)).waitFor();
  await offer.getByRole("button", { name: "Diese Zeit reservieren" }).click();
  await offer.getByText(/ist für dich reserviert/).waitFor();
  assert.equal(freeRooms(shop, window), "2 von 3 frei");
  await offer.getByRole("button", { name: "In den Warenkorb" }).click();
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const [[order]] = stored(shop, "SELECT id FROM orders WHERE tenant=:'shop';");
  assert.deepEqual(
    stored(
      shop,
      `SELECT order_id, starts_at, ends_at FROM capacity_allocations WHERE tenant=:'shop';`,
    ),
    [[order, String(window.start), String(window.end)]],
    "The order claims the reserved window",
  );

  // The meter of the ordered power reports twice; the shop counts both readings.
  const month = new Date().toISOString().slice(0, 7);
  for (const [reading, quantity] of [
    ["first", 90],
    ["second", 47],
  ])
    await api(page, shop, "/api/merchant/commerce/metering/record", {
      method: "POST",
      data: {
        subscriptionId: order,
        periodKey: month,
        meterUnit: "kWh",
        externalEventId: reading,
        source: "journey",
        quantity,
      },
    });
  offer = await open();
  const [[units, unit]] = stored(
    shop,
    `SELECT sum(quantity), meter_unit FROM usage_measurements WHERE tenant=:'shop' AND subscription_id='${order}' GROUP BY meter_unit;`,
  );
  assert.equal(units, "137");
  await offer.getByText(`${units} ${unit}`, { exact: true }).waitFor();
  await offer.getByText("Noch nicht abgerechnet").waitFor();
  // Once the month is billed, the page names the amount of that bill.
  await api(page, shop, "/api/merchant/commerce/metering/rate", {
    method: "POST",
    data: { subscriptionId: order, periodKey: month },
  });
  offer = await open();
  const [[billed]] = stored(
    shop,
    `SELECT total_minor FROM usage_period_ratings WHERE tenant=:'shop' AND subscription_id='${order}';`,
  );
  assert.equal(billed, String(500 + (Number(units) - 100) * 5));
  await offer.getByText(euro(billed / 100), { exact: true }).waitFor();
  // The page names the right by the line of the order that grants it, as the cart showed it.
  const rights = stored(
    shop,
    "SELECT l->>'label', e.state FROM order_entitlements e JOIN orders o ON o.tenant=e.tenant AND o.id=e.order_id, jsonb_array_elements(o.data->'cart'->'lineItems') l WHERE e.tenant=:'shop' AND e.id='ent_'||o.id||'_'||(l->'offer'->>'lineId');",
  );
  assert.equal(rights.length, 1, JSON.stringify(rights));
  const right = offer.getByRole("listitem").filter({ hasText: rights[0][0] });
  await right
    .getByText({ pending: "Ausstehend", active: "Aktiv" }[rights[0][1]], {
      exact: true,
    })
    .waitFor();
});

// 29. An offer embedded in a page of another origin: the visitor reserves and fills the cart there, and buys in the
//     shop's own checkout.
await journey("embedded-offer", "de-DE", async (page) => {
  const shop = shops.embedded;
  const refused = [];
  page.on("console", (message) => {
    if (/CORS|Content Security Policy/.test(message.text()))
      refused.push(message.text());
  });
  await page.goto(shop.page);
  assert.notEqual(new URL(page.url()).origin, new URL(base).origin);
  const element = page.locator("veyndo-commerce-flow");
  await element
    .getByText(priceOf(shop, ["bag", "coat"]))
    .first()
    .waitFor();
  const window = await chooseWindow(
    page,
    element,
    "2027-05-03T10:00",
    "2027-05-03T12:00",
  );
  await element.getByText(freeRooms(shop, window)).waitFor();
  await element.getByRole("button", { name: "Diese Zeit reservieren" }).click();
  await element.getByText(/ist für dich reserviert/).waitFor();
  assert.equal(freeRooms(shop, window), "2 von 3 frei");
  await element
    .getByRole("button", { name: "In den Warenkorb", exact: true })
    .click();
  await element.getByRole("button", { name: /Zur Kasse/ }).click();
  await page.waitForURL((url) => url.origin === new URL(base).origin);
  await declineOptionalTracking(page);
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await guestDetails(checkout, "magazine-reader@example.test");
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  const [[order, lines]] = stored(
    shop,
    "SELECT id, jsonb_array_length(data->'lineItems') FROM orders WHERE tenant=:'shop';",
  );
  assert.equal(lines, "2");
  assert.deepEqual(
    stored(
      shop,
      "SELECT order_id, starts_at, ends_at FROM capacity_allocations WHERE tenant=:'shop';",
    ),
    [[order, String(window.start), String(window.end)]],
    "The order claims the window reserved on the other website",
  );
  // Each embedded offer keeps a cart of its own, so an offer that is ordered on its own never meets the items of another one.
  await page.goto(`${shop.page}both`);
  const offers = page.locator("veyndo-commerce-flow");
  for (const [i, day] of ["05", "06"].entries())
    await takeOffer(page, offers.nth(i), day);
  for (const i of [0, 1])
    await offers
      .nth(i)
      .getByRole("button", { name: /Zur Kasse/ })
      .waitFor();
  assert.equal(await page.getByText("wird einzeln bestellt").count(), 0);
  assert.deepEqual(
    stored(
      shop,
      "SELECT jsonb_agg(DISTINCT split_part(l->'offer'->>'offerId','@',1)) FROM carts c, jsonb_array_elements(c.data->'items') l WHERE c.tenant=:'shop' AND l ? 'offer' GROUP BY c.token ORDER BY 1;",
    ).flat(),
    ['["offer:studio-day"]', '["offer:studio-day"]', '["offer:studio-week"]'],
    "The ordered cart and the two open ones hold one offer each",
  );
  assert.deepEqual(refused, []);
});

/** Signs a customer in at the storefront and leaves the account open. */
async function openAccount(page, shop, customer) {
  await page.goto(`${base}/?shop=${shop.id}`);
  await declineOptionalTracking(page);
  await page.getByRole("button", { name: "Mein Konto" }).click();
  await page.getByRole("textbox", { name: "E-Mail" }).fill(customer.email);
  await page.getByLabel("Passwort", { exact: true }).fill(customer.password);
  await page.locator("form").getByRole("button", { name: "Anmelden" }).click();
  const account = page.getByRole("dialog", { name: "Mein Konto" });
  await account
    .getByRole("heading", { name: /Record/ })
    .first()
    .waitFor();
  return account;
}
/** Reserves a time of the offer and puts the whole offer in the cart, as every surface lets its buyer do. */
async function takeOffer(page, offer, day) {
  const window = await chooseWindow(
    page,
    offer,
    `2027-06-${day}T09:00`,
    `2027-06-${day}T17:00`,
  );
  await offer.getByRole("button", { name: "Diese Zeit reservieren" }).click();
  await offer.getByText(/ist für dich reserviert/).waitFor();
  await offer
    .getByRole("button", { name: "In den Warenkorb", exact: true })
    .click();
  return window;
}
async function placeOrder(page) {
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await checkout.getByRole("button", { name: "Bestellung prüfen" }).click();
  await checkout
    .getByRole("button", { name: /^Zahlungspflichtig bestellen/ })
    .click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
}
/** Runs `steps` for another person in a browser of their own. */
async function apart(steps) {
  const context = await browser.newContext({ locale: "de-DE" });
  const page = await context.newPage();
  page.setDefaultTimeout(20000);
  try {
    await steps(page);
  } catch (error) {
    await page
      .screenshot({
        path: path.join(screens, "one-business-person.png"),
        fullPage: true,
      })
      .catch(() => {});
    throw error;
  } finally {
    await context.close();
  }
}

// 30. One shop sells, rents and bills usage in one offer. A customer buys it in the shop, a cashier sells it at the counter,
//     an employee orders it for a company and a reader of another website buys it there: four agreements of one published
//     version. The partner sees its share of an order and nothing else, and a person of another company sees none of it.
await journey("one-business", "de-DE", async (page) => {
  const shop = shops.portals;
  const { people } = shop;
  const orders = () =>
    stored(
      shop,
      "SELECT o.id, o.data->>'channel', k.model_lock_id FROM orders o JOIN kernel_agreements k ON k.tenant=o.tenant AND k.idempotency_key IN ('checkout:order:'||o.id, o.id) WHERE o.tenant=:'shop' ORDER BY o.created_at, k.id;",
    );
  const bought = async (count, how) =>
    (
      await eventually(
        page,
        orders,
        (rows) => rows.length >= count,
        `${how} created no agreement`,
      )
    ).at(-1)[0];

  // Everybody reads the name the shop gave the offer, wherever it is sold and in every record of it.
  const day = "Ein Tag in unserer Werkstatt";
  // The shop: the page of bookable offers, then the account of the buyer.
  let account = await openAccount(page, shop, people.shopper);
  await page.goto("about:blank");
  await page.goto(`${base}/?shop=${shop.id}#booking`);
  await page.getByRole("link", { name: "Marktplatz" }).waitFor();
  const booking = page.getByRole("region", { name: "Angebote", exact: true });
  await booking.getByText(day).first().waitFor();
  await takeOffer(page, booking, "01");
  await page
    .getByRole("dialog", { name: "Zur Kasse" })
    .getByText(`${day} – Werkzeugkoffer`)
    .first()
    .waitFor();
  await placeOrder(page);
  await bought(1, "The shop");
  await page.goto("about:blank");
  await page.goto(`${base}/?shop=${shop.id}`);
  await page.getByRole("button", { name: "Mein Konto" }).click();
  account = page.getByRole("dialog", { name: "Mein Konto" });
  await account
    .getByRole("region", { name: "Mieten und Rückgaben" })
    .getByText("Hebebühne")
    .waitFor();
  await account
    .getByRole("region", { name: "Verträge" })
    .getByText(day)
    .first()
    .waitFor();
  // Nobody shared a payment with this person, so there is no partner portal.
  assert.equal(
    await account.getByRole("button", { name: "Partnerportal" }).count(),
    0,
  );

  // The counter sells the same offer with a time of its own.
  await apart(async (counter) => {
    await signIn(counter, shop, "pos");
    const sold = counter.getByRole("region", { name: "Angebote", exact: true });
    await sold.getByText(day).first().waitFor();
    await takeOffer(counter, sold, "02");
    await counter.getByText("Teil eines Angebots").first().waitFor();
    await counter
      .getByRole("textbox", { name: "Erhaltenes Bargeld" })
      .fill("500");
    await counter.getByRole("button", { name: "Verkauf abschließen" }).click();
    await counter.getByRole("heading", { name: "Verkauf erfasst" }).waitFor();
  });
  await bought(2, "The counter");

  // An employee orders it for the company.
  let companyOrder;
  await apart(async (buyer) => {
    const own = await openAccount(buyer, shop, people.buyer);
    await own.getByRole("button", { name: "Firmeneinkauf" }).click();
    await own
      .getByRole("button", { name: "Diese Einkaufsabteilung verwenden" })
      .click();
    const offers = own.getByRole("region", {
      name: "Angebote für deine Firma",
    });
    await offers.getByText(day).first().waitFor();
    await takeOffer(buyer, offers, "03");
    await placeOrder(buyer);
    companyOrder = await bought(3, "The company portal");
    await buyer.goto("about:blank");
    await buyer.goto(`${base}/?shop=${shop.id}`);
    await buyer.getByRole("button", { name: "Mein Konto" }).click();
    const again = buyer.getByRole("dialog", { name: "Mein Konto" });
    await again.getByRole("button", { name: "Firmeneinkauf" }).click();
    await again
      .getByRole("region", { name: "Mieten und Rückgaben" })
      .getByText("Hebebühne")
      .waitFor();
  });

  // A reader of another website buys it there.
  await apart(async (reader) => {
    await reader.goto(shop.pages.de);
    const element = reader.locator("veyndo-commerce-flow");
    await element.getByText(day).first().waitFor();
    await takeOffer(reader, element, "04");
    await element.getByRole("button", { name: /Zur Kasse/ }).click();
    await reader.waitForURL((url) => url.origin === new URL(base).origin);
    await declineOptionalTracking(reader);
    await guestDetails(
      reader.getByRole("dialog", { name: "Zur Kasse" }),
      "workshop-reader@example.test",
    );
    await placeOrder(reader);
  });
  await bought(4, "The other website");

  const made = orders();
  assert.equal(made.length, 4, "Each purchase creates one agreement");
  assert.equal(new Set(made.map(([id]) => id)).size, 4);
  assert.deepEqual(
    [...new Set(made.map(([, , lock]) => lock.split("#")[0].split(":")[0]))],
    ["werkstatt-tag@1.0.0"],
    JSON.stringify(made),
  );
  assert.equal(
    new Set(made.map(([, , lock]) => lock)).size,
    1,
    "All four agree to the same version",
  );
  assert.equal(made.filter(([, channel]) => channel === "pos").length, 1);

  const [[number]] = stored(
    shop,
    `SELECT data->>'orderNumber' FROM orders WHERE tenant=:'shop' AND id='${companyOrder}';`,
  );
  // The merchant divides the payment of the company's order; the partner is chosen from the companies of the shop.
  await apart(async (merchant) => {
    await signIn(merchant, shop);
    await merchant.goto(
      `${base}/?shop=${shop.id}&studio=modularCommerce&view=reservations#merchant`,
    );
    await merchant
      .getByRole("region", { name: "Übergaben und Rückgaben", exact: true })
      .getByRole("button", { name: `Bestellung ${number} öffnen` })
      .click();
    await merchant
      .getByRole("region", { name: "Was noch offen ist" })
      .getByRole("row")
      .filter({ hasText: "Betrag aufteilen und auszahlen" })
      .getByRole("button", { name: /^Betrag aufteilen:/ })
      .click();
    const form = merchant.getByRole("dialog", { name: /^Betrag aufteilen:/ });
    // The companies of the shop are offered as partners, so that the share reaches a portal.
    await form
      .locator("datalist option[value=hofladen]")
      .waitFor({ state: "attached" });
    await form.getByLabel("Partner").fill("hofladen");
    await form.getByLabel(/^Betrag/).fill("75,00");
    await form
      .getByRole("button", { name: "Weiteren Anteil hinzufügen" })
      .click();
    await form.getByLabel("Partner").nth(1).fill("marktplatz");
    await form
      .getByLabel(/^Betrag/)
      .nth(1)
      .fill("25,00");
    await form.getByRole("button", { name: "Bestätigen" }).click();
    await form.waitFor({ state: "hidden" });
  });
  await apart(async (partner) => {
    const own = await openAccount(partner, shop, people.partner);
    await own.getByRole("button", { name: "Partnerportal" }).click();
    const payouts = own.getByRole("region", { name: "Auszahlungen" });
    await payouts.getByText(`Dein Anteil: ${euro(75)}`).waitFor();
    await payouts.getByText(new RegExp(number)).waitFor();
    await payouts.getByText(day).first().waitFor();
    assert.equal(await payouts.getByRole("listitem").count(), 1);
    await own
      .getByRole("region", { name: "Angebote, an denen du beteiligt bist" })
      .getByText("Werkzeugkoffer")
      .first()
      .waitFor();
    // The partner is not told who bought, what was rented or what the others ordered.
    const text = await own.textContent();
    for (const [id] of made) assert.ok(!text.includes(id));
    assert.ok(!text.includes("Hebebühne · "));
  });
  await apart(async (stranger) => {
    const own = await openAccount(stranger, shop, people.stranger);
    await own.getByRole("button", { name: "Partnerportal" }).click();
    await own
      .getByRole("region", { name: "Auszahlungen" })
      .getByRole("status")
      .waitFor();
    assert.equal(
      await own
        .getByRole("region", { name: "Auszahlungen" })
        .getByRole("listitem")
        .count(),
      0,
    );
    await own.getByRole("button", { name: "Firmeneinkauf" }).click();
    const rentals = own.getByRole("region", { name: "Mieten und Rückgaben" });
    await rentals.getByText("Hier ist noch nichts.").waitFor();
    assert.equal(await rentals.getByRole("listitem").count(), 0);
    const store = async (route, data, headers = {}) => {
      const answer = await stranger.request.fetch(base + route, {
        method: data ? "POST" : "GET",
        data,
        headers: { "x-tenant": shop.id, ...headers },
      });
      return [answer.status(), await answer.json()];
    };
    const [, cart] = await store("/store-api/checkout/cart", {});
    const [, session] = await store(
      "/store-api/account/login",
      { email: people.stranger.email, password: people.stranger.password },
      { "sw-context-token": cart.token },
    );
    const of = (company) =>
      store(`/store-api/account/commerce?company=${company}`, undefined, {
        "x-customer-token": session.customerToken,
      });
    const answers = {
      own: await of("fremd"),
      other: await of("acme"),
      partner: await of("hofladen"),
    };
    assert.equal(answers.own[0], 200);
    assert.deepEqual(
      [
        answers.own[1].rentals,
        answers.own[1].agreements,
        answers.own[1].shares,
      ],
      [[], [], []],
    );
    assert.deepEqual(
      [answers.other[0], answers.partner[0]],
      [403, 403],
      JSON.stringify(answers),
    );
  });
});

// 31. An offer of several parts is ordered on its own. The shopper has a coat in the cart, starts a second order for the offer
//     and signs in: both carts belong to the account, and after the sign-out no token of this browser opens either.
await journey("second-order", "de-DE", async (page) => {
  const shop = shops.second;
  const carts = () =>
    stored(
      shop,
      "SELECT coalesce(data->>'customer_id','-'), jsonb_array_length(data->'items'), token FROM carts WHERE tenant=:'shop' AND status='open' AND jsonb_array_length(data->'items')>0 ORDER BY 2;",
    );
  await page.goto(`${base}/products/coat?shop=${shop.id}`);
  await declineOptionalTracking(page);
  await page.getByRole("button", { name: "In den Warenkorb" }).click();
  const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
  await checkout.getByText("249,00 €").first().waitFor();

  await page.goto("about:blank");
  await page.goto(`${base}/?shop=${shop.id}#marketplace`);
  const market = page.getByRole("region", { name: "Marktplatz" });
  await market.getByText("Kurstag").first().waitFor();
  await market
    .getByRole("button", { name: "In den Warenkorb", exact: true })
    .click();
  const question = page.getByRole("dialog", {
    name: "Das braucht eine eigene Bestellung",
  });
  await question
    .getByRole("button", { name: "Zweite Bestellung beginnen" })
    .click();
  const waiting = "Du hast noch einen Warenkorb: 1 Artikel · 249,00 €";
  await checkout.getByText("Kurstag – Kursbuch").first().waitFor();
  await checkout.getByText(waiting).waitFor();
  const guest = carts();
  assert.deepEqual(
    guest.map(([owner, lines]) => [owner, lines]),
    [
      ["-", "1"],
      ["-", "3"],
    ],
  );

  // The account takes both carts, and the one that waits is still offered after the page was loaded again.
  const account = await openAccount(page, shop, shop.shopper);
  const own = carts();
  assert.deepEqual(
    own.map(([owner, lines]) => [owner, lines]),
    [
      [shop.shopper.id, "1"],
      [shop.shopper.id, "3"],
    ],
  );
  assert.ok(
    own.every(([, , token]) => !guest.some(([, , before]) => before === token)),
    "Every cart got another token",
  );
  await account.getByRole("button", { name: "Schließen" }).first().click();
  await page
    .getByRole("button", { name: /^Warenkorb/ })
    .first()
    .click();
  await checkout.getByText(waiting).waitFor();
  await checkout
    .getByRole("button", { name: "Mit diesem Warenkorb weitermachen" })
    .click();
  await checkout.getByText(/Du hast noch einen Warenkorb: 3 Artikel/).waitFor();
  await checkout.getByText("249,00 €").first().waitFor();

  await page.goto("about:blank");
  await page.goto(`${base}/?shop=${shop.id}`);
  await page.getByRole("button", { name: "Mein Konto" }).click();
  await page
    .getByRole("dialog", { name: "Mein Konto" })
    .getByRole("button", { name: "Abmelden" })
    .click();
  const left = await eventually(
    page,
    carts,
    (rows) => rows.every(([owner]) => owner === "-"),
    "A cart still leads to the customer",
  );
  assert.ok(
    left.every(([, , token]) => !own.some(([, , before]) => before === token)),
    "No cart opens under its earlier token",
  );
  await page
    .getByRole("dialog", { name: "Mein Konto" })
    .getByRole("button", { name: "Anmelden" })
    .first()
    .waitFor();
  const kept = await page.evaluate(() =>
    Object.keys(localStorage).filter((key) => key.endsWith(":waiting")),
  );
  assert.deepEqual(kept, []);
});

/** What the merchant, the buyer and the pages of the hire read, by the language they use the shop in. */
const hireWords = {
  "de-DE": {
    signIn: ["E-Mail", /^Passwort/, "Anmelden", "Abmelden"],
    privacy: ["Datenschutzauswahl", "Optionales ablehnen"],
    models: [
      /^Verleih & Rückgabe/,
      /^Digitale Leistung/,
      /^Termin/,
      /^Zubehörkiste/,
      /^Begleiteter Start/,
      /^Dienstleistungen/,
    ],
    compose: "Geschäftsmodelle kombinieren",
    products: "Produkt, das den Preis bestimmt (ID oder Nummer)",
    pools: "Kapazitätspool",
    editor: [
      "Wie die Teile zusammengehören",
      "Beziehung hinzufügen",
      "Beziehung",
      "Erster Teil",
      "Zweiter Teil",
    ],
    fields: {
      condition: "Bedingung",
      compensationPolicy: "Was dann geschieht",
      temporalAnchor: "Zeitpunkt",
      resourceKey: "Gemeinsame Buchung von",
    },
    judged: ["Wird in diesem Shop ausgeführt", "Nicht möglich"],
    impossible:
      "Nur eine kostenlose Leistung oder ein kostenloser Zugang kann später kommen, und nur nach etwas, das Digitale Leistung & Rechte festhält",
    sentences: [
      "Digitale Leistung & Rechte beginnt, wenn Verleih & Rückgabe beginnt",
      "Digitale Leistung & Rechte endet mit Verleih & Rückgabe",
      "Verleih & Rückgabe und Termin- & Kapazitätsbuchung nutzen dieselbe Buchung von excavator",
      "Der Kunde nimmt entweder Zubehörkiste oder Begleiteter Start",
      "Dienstleistungen kommt hinzu, wenn Verleih & Rückgabe beschädigt ist",
    ],
    publish: [
      "Modell-ID",
      "Erstellen und prüfen",
      "Gemeinsames Angebot veröffentlichen",
    ],
    buy: [
      "Angebote",
      "Start",
      "Ende",
      "Diese Zeit reservieren",
      /ist für dich reserviert/,
      "Wähle eines",
      "In den Warenkorb",
    ],
    order: [
      "Zur Kasse",
      "Bestellung prüfen",
      /^Zahlungspflichtig bestellen/,
      "Vorfreude steht dir gut.",
    ],
    account: "Mein Konto",
    inspection: "Dienstleistungen",
    waits: "Beginnt, wenn du Bagger bekommst",
    over: /^Beendet am .* zusammen mit Bagger$/,
    owed: ["Was noch offen ist", "Teile des Angebots", "Bestätigen"],
    steps: {
      handover: "Übergeben",
      damage: "Schaden erfassen",
      end: "Aus der Bestellung nehmen",
    },
    states: {
      running: "Läuft",
      ended: "Beendet",
      waiting: "Noch nicht begonnen",
      withdrawn: "Zurückgenommen",
    },
    goes: (part, amount) =>
      `${part} wird zurückgenommen; der Preis beträgt ${amount}.`,
    owes: (amount) =>
      `Du schuldest dem Kunden ${amount}. Erstatte den Betrag in der Zahlung der Bestellung.`,
  },
  "es-ES": {
    signIn: [
      "Correo electrónico",
      /^Contraseña/,
      "Iniciar sesión",
      "Cerrar sesión",
    ],
    privacy: ["Opciones de privacidad", "Rechazar opcionales"],
    models: [
      /^Alquiler y entrega/,
      /^Acceso digital/,
      /^Reserva de capacidad/,
      /^Caja de accesorios/,
      /^Inicio con ayuda/,
      /^Servicios/,
    ],
    compose: "Combinar modelos de negocio",
    products: "Producto que fija el precio (ID o número)",
    pools: "Grupo de capacidad",
    editor: [
      "Cómo se relacionan las partes",
      "Añadir una relación",
      "Relación",
      "Primera parte",
      "Segunda parte",
    ],
    fields: {
      condition: "Condición",
      compensationPolicy: "Qué ocurre entonces",
      temporalAnchor: "Momento",
      resourceKey: "Reserva común de",
    },
    judged: ["Esta tienda lo aplica", "No es posible"],
    impossible:
      "Solo un servicio o un acceso gratuitos pueden añadirse después, y solo tras algo que Acceso digital registra",
    sentences: [
      "Acceso digital empieza cuando empieza Alquiler y entrega",
      "Acceso digital termina con Alquiler y entrega",
      "Alquiler y entrega y Reserva de capacidad usan la misma reserva de excavator",
      "El cliente elige Caja de accesorios o Inicio con ayuda",
      "Servicios se añade cuando Alquiler y entrega está dañado",
    ],
    publish: [
      "ID del modelo",
      "Generar y revisar",
      "Publicar oferta combinada",
    ],
    buy: [
      "Ofertas",
      "Inicio",
      "Fin",
      "Reservar este horario",
      /queda reservado para ti/,
      "Elige una",
      "Añadir al carrito",
    ],
    order: [
      "Finalizar compra",
      "Revisar pedido",
      /^Pedido con obligación de pago/,
      "Algo bonito te espera.",
    ],
    account: "Mi cuenta",
    inspection: "Servicios",
    waits: "Empieza cuando recibes Excavadora",
    over: /^Finalizó el .* junto con Excavadora$/,
    owed: ["Lo que falta por hacer", "Partes de la oferta", "Confirmar"],
    steps: { handover: "Entregar", damage: "Registrar daño", end: "Finalizar" },
    states: {
      running: "En curso",
      ended: "Finalizado",
      waiting: "Sin empezar",
      withdrawn: "Retirado",
    },
    goes: (part, amount) => `${part} se retira; su precio es de ${amount}.`,
    owes: (amount) =>
      `Debes ${amount} al cliente. Reembólsalo en el pago del pedido.`,
  },
};

/** The relations the merchant states for the hire: a kind, its two parts and what the kind asks for. */
const hireRelations = [
  [
    "temporal_coupling",
    "rental",
    "digital-access",
    { temporalAnchor: "after_start" },
  ],
  [
    "compensates_with",
    "rental",
    "digital-access",
    { compensationPolicy: "terminate" },
  ],
  [
    "shared_resource",
    "rental",
    "booking-capacity",
    { resourceKey: "excavator" },
  ],
  ["alternative", "kit", "guided-start", {}],
  ["conditional", "digital-access", "services", { condition: "damaged" }],
];

/**
 * 35. The hire of a machine from Studio to the inspection after its damage. The merchant says how the parts belong together, repairs
 *     the relation the shop refuses and publishes. The buyer chooses one of two parts, books one time for machine and briefing and
 *     pays. Access opens with the handover and ends with the damage. Ending the machine of a second order shows the amount first.
 */
async function composedHire(page, shop, locale) {
  const w = hireWords[locale];
  const [machine, manual, briefing, kit, start] = shop.names;
  const money = (amount) =>
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency: "EUR",
    }).format(amount);
  const records = async (kind, order) =>
    (
      await api(
        page,
        shop,
        `/api/merchant/commerce/records/${kind}?order=${order}`,
      )
    ).elements;
  const press = (part, name, exact = true) =>
    part.getByRole("button", { name, exact }).click();
  const enter = async (one, person) => {
    await one.getByRole("textbox", { name: w.signIn[0] }).fill(person.email);
    await one
      .getByRole("textbox", { name: w.signIn[1] })
      .or(one.getByLabel(w.signIn[1]))
      .first()
      .fill(person.password);
    await one
      .locator("form")
      .getByRole("button", { name: w.signIn[2], exact: true })
      .last()
      .click();
  };
  const visit = async (one, address) => {
    await one.goto("about:blank");
    await one.goto(`${base}/?shop=${shop.id}&language=${locale}${address}`);
  };

  await visit(page, "&studio=modularCommerce#merchant");
  await enter(page, shop);
  await page.getByRole("button", { name: w.signIn[3] }).waitFor();
  const compose = page.getByRole("region", { name: w.compose });
  for (const model of w.models)
    await compose.getByRole("checkbox", { name: model }).check();
  const products = compose
    .getByRole("group", { name: w.products })
    .getByRole("textbox");
  for (const [at, product] of shop.products.entries())
    await products.nth(at).fill(product);
  const pools = compose
    .getByRole("group", { name: w.pools })
    .getByRole("textbox");
  for (const at of [0, 1]) await pools.nth(at).fill("excavator");
  const [heading, add, kindField, first, second] = w.editor;
  const editor = compose.getByRole("group", { name: heading });
  const rows = editor.locator(":scope > * > fieldset");
  const choose = (row, label, value) =>
    row.getByLabel(label, { exact: true }).selectOption(value);
  for (const [at, [kind, from, to, more]] of hireRelations.entries()) {
    await press(editor, add);
    const row = rows.nth(at);
    await choose(row, kindField, kind);
    await choose(row, first, from);
    await choose(row, second, to);
    for (const [field, value] of Object.entries(more))
      await choose(row, w.fields[field], value);
  }
  // Access cannot come back damaged: the shop says so beside that sentence, and every other one is carried out.
  const [carried, refused] = w.judged;
  const last = rows.nth(hireRelations.length - 1);
  await last.getByText(refused, { exact: true }).waitFor();
  await last.getByText(w.impossible).waitFor();
  assert.equal(
    await editor.getByText(carried, { exact: true }).count(),
    hireRelations.length - 1,
  );
  await page.screenshot({
    path: path.join(screens, `relations-${locale}.png`),
    fullPage: true,
  });
  await choose(last, first, "rental");
  await editor
    .getByText(carried, { exact: true })
    .nth(hireRelations.length - 1)
    .waitFor();
  assert.deepEqual(
    await rows.locator(":scope > legend").allTextContents(),
    w.sentences,
  );
  await compose.getByLabel(w.publish[0]).fill("machine-hire");
  await press(compose, w.publish[1]);
  await press(compose, w.publish[2]);
  const published = async () =>
    (await api(page, shop, "/store-api/commerce/models")).models.find(
      ({ id }) => id === "machine-hire",
    )?.offerPlan;
  const plan = await eventually(
    page,
    published,
    (one) => !!one,
    "The offer was never published",
  );
  assert.deepEqual(
    [plan.choices, plan.later],
    [[["guided-start", "kit"]], ["services"]],
  );

  // The buyer: one choice, one time for the machine and the briefing on it, one payment.
  const buy = async (buyer, choice, days) => {
    await visit(buyer, "#booking");
    const offer = buyer.getByRole("region", { name: w.buy[0], exact: true });
    const parts = offer.getByRole("group", { name: w.buy[5] });
    await parts.getByRole("radio", { name: new RegExp(`^${choice}`) }).check();
    const apartBy = await parts.locator("label").evaluateAll((labels) =>
      labels.map(({ children: [button, words] }) => {
        const [one, other] = [button, words].map((part) =>
          part.getBoundingClientRect(),
        );
        return Math.abs(one.top + one.bottom - other.top - other.bottom) / 2;
      }),
    );
    assert.ok(
      apartBy.length === 2 && apartBy.every((pixels) => pixels <= 2),
      `Each part stands beside its button: ${apartBy}`,
    );
    assert.equal(
      await offer.getByLabel(w.buy[1], { exact: true }).count(),
      1,
      "Machine and briefing have one time",
    );
    await offer
      .getByLabel(w.buy[1], { exact: true })
      .fill(`2027-06-${days[0]}T09:00`);
    await offer
      .getByLabel(w.buy[2], { exact: true })
      .fill(`2027-06-${days[1]}T17:00`);
    await press(offer, w.buy[3]);
    await offer.getByText(w.buy[4]).waitFor();
    await press(offer, w.buy[6]);
    const checkout = buyer.getByRole("dialog", { name: w.order[0] });
    for (const part of [machine, manual, briefing, choice])
      await checkout.getByText(part).first().waitFor();
    assert.equal(
      await checkout.getByText(choice === kit ? start : kit).count(),
      0,
      "The other choice is not in the cart",
    );
    await press(checkout, w.order[1]);
    await press(checkout, w.order[2], false);
    await buyer.getByRole("heading", { name: w.order[3] }).waitFor();
    const [[order, total]] = stored(
      shop,
      "SELECT id, data->>'amountTotal' FROM orders WHERE tenant=:'shop' ORDER BY created_at DESC LIMIT 1;",
    );
    assert.equal(Number(total), 195);
    // The payment provider reports the money.
    const { revision } = await api(page, shop, `/api/merchant/orders/${order}`);
    await api(page, shop, `/api/merchant/orders/${order}/transition`, {
      method: "POST",
      data: {
        kind: "payment",
        state: "paid",
        revision,
        requestKey: crypto.randomUUID(),
      },
    });
    return order;
  };
  const rights = (buyer) => buyer.getByRole("dialog", { name: w.account });
  const account = async (buyer) => {
    await visit(buyer, "");
    await press(buyer, w.account, false);
    return rights(buyer);
  };
  await apart(async (buyer) => {
    await visit(buyer, "");
    const banner = buyer.getByRole("dialog", { name: w.privacy[0] });
    await press(banner, w.privacy[1]);
    await press(buyer, w.account, false);
    await enter(buyer, shop.customer);
    await rights(buyer)
      .getByRole("heading", { name: /Record/ })
      .first()
      .waitFor();
    const order = await buy(buyer, start, ["01", "03"]);
    assert.equal(
      (await records("reservations", order)).length,
      1,
      "One booking",
    );
    assert.deepEqual(
      (await records("entitlements", order)).map(({ state }) => state),
      ["pending"],
    );
    await (await account(buyer)).getByText(w.waits).waitFor();

    // The merchant hands the machine over; access is open, for the buyer too.
    await visit(page, `&studio=orders&entity=${order}#merchant`);
    const owed = page.getByRole("region", { name: w.owed[0] });
    const part = (name) =>
      owed
        .getByRole("table", { name: w.owed[1] })
        .getByRole("row")
        .filter({ has: page.getByRole("cell", { name, exact: true }) });
    const step = async (name) => {
      await owed
        .getByRole("button", { name: new RegExp(`^${name}`) })
        .first()
        .click();
      await press(page.getByRole("dialog"), w.owed[2]);
      await page.getByRole("dialog").waitFor({ state: "hidden" });
    };
    await step(w.steps.handover);
    await part(manual).getByText(w.states.running, { exact: true }).waitFor();
    assert.deepEqual(
      (await records("entitlements", order)).map(({ state }) => state),
      ["active"],
    );
    const open = await account(buyer);
    await open.getByText(manual).first().waitFor();
    assert.equal(await open.getByText(w.waits).count(), 0);
    await buyer.screenshot({
      path: path.join(screens, `access-open-${locale}.png`),
    });

    // It comes back damaged: access has ended with it, and the inspection stands in the order.
    await step(w.steps.damage);
    await part(manual).getByText(w.states.ended, { exact: true }).waitFor();
    assert.deepEqual(
      (await records("entitlements", order)).map(({ state }) => state),
      ["revoked"],
    );
    const { obligations } = await api(
      page,
      shop,
      `/api/merchant/commerce/orders/${order}/obligations`,
    );
    const inspection = obligations.filter(({ nodeKey }) =>
      nodeKey.startsWith("services:"),
    );
    assert.deepEqual(
      inspection.map(({ state }) => state),
      ["ready"],
      JSON.stringify(obligations),
    );
    await part(w.inspection)
      .getByText(w.states.waiting, { exact: true })
      .waitFor();
    await page.screenshot({
      path: path.join(screens, `damaged-${locale}.png`),
      fullPage: true,
    });
    await (await account(buyer)).getByText(w.over).waitFor();
    await buyer.screenshot({
      path: path.join(screens, `access-over-${locale}.png`),
    });

    // A second order with the other choice: ending its machine shows what goes and what is owed before anything happens.
    const other = await buy(buyer, kit, ["10", "12"]);
    await visit(page, `&studio=orders&entity=${other}#merchant`);
    await part(machine)
      .getByRole("button", { name: new RegExp(`^${w.steps.end}`) })
      .click();
    const dialog = page.getByRole("dialog");
    await dialog.getByText(w.goes(machine, money(150))).waitFor();
    await dialog.getByText(w.goes(manual, money(10))).waitFor();
    await page.screenshot({
      path: path.join(screens, `end-part-${locale}.png`),
    });
    const before = await api(
      page,
      shop,
      `/api/merchant/commerce/orders/${other}/obligations`,
    );
    assert.ok(
      before.parts.every(({ state }) => state === "waiting"),
      JSON.stringify(before.parts),
    );
    const shown = await dialog.innerText();
    await press(dialog, w.owed[2]);
    await part(machine)
      .getByText(w.states.withdrawn, { exact: true })
      .waitFor();
    await part(manual).getByText(w.states.withdrawn, { exact: true }).waitFor();
    const [[back]] = stored(
      shop,
      `SELECT data->'returns'->0->>'refundMinor' FROM orders WHERE tenant=:'shop' AND id='${other}';`,
    );
    assert.ok(
      shown.includes(w.owes(money(Number(back) / 100))),
      `${back}: ${shown}`,
    );
    assert.deepEqual(
      (await records("entitlements", other)).map(({ state }) => state),
      ["revoked"],
    );
  });
}
await journey("composed-hire", "de-DE", (page) =>
  composedHire(page, shops.hire, "de-DE"),
);
await journey("composed-hire-spanish", "es-ES", (page) =>
  composedHire(page, shops.alquiler, "es-ES"),
);

const axeSource =
  process.env.AXE_PATH && readFileSync(process.env.AXE_PATH, "utf8");
/** What a phone does not show, what axe refuses and what the keyboard cannot reach in `part` of the page. */
async function surfaceProblems(page, part) {
  const problems = await part.evaluate((root) => {
    const found = [];
    const width = document.documentElement.clientWidth;
    if (document.scrollingElement.scrollWidth > width)
      found.push(
        `the page is ${document.scrollingElement.scrollWidth} wide on a screen of ${width}`,
      );
    const name = (element) =>
      `${element.tagName.toLowerCase()}.${[...element.classList].join(".")} "${(element.textContent ?? "").trim().slice(0, 40)}"`;
    const sideways = (element) =>
      ["auto", "scroll"].includes(getComputedStyle(element).overflowX) &&
      element.scrollWidth > element.clientWidth + 1;
    const beyond = (element) => {
      const box = element.getBoundingClientRect();
      return (
        box.width > 1 &&
        box.height > 1 &&
        (box.right > width + 1 || box.left < -1)
      );
    };
    // The innermost element names the cause.
    const visit = (element) => {
      if (!element.checkVisibility()) return false;
      if (sideways(element))
        return found.push(`scrolls sideways: ${name(element)}`) > 0;
      const inside = [...element.children].map(visit).some(Boolean);
      return (
        inside ||
        (beyond(element) &&
          found.push(`beyond the screen: ${name(element)}`) > 0)
      );
    };
    visit(root);
    return found.slice(0, 12);
  });
  await page.evaluate((source) => window.axe ?? (0, eval)(source), axeSource);
  problems.push(
    ...(await part.evaluate(async (root) => {
      const shadow = root.getRootNode();
      const result = await window.axe.run(
        shadow === document ? root : shadow.host,
        { resultTypes: ["violations"] },
      );
      return result.violations.map(
        (rule) =>
          `axe ${rule.id} (${rule.impact}): ${rule.nodes
            .slice(0, 3)
            .map((node) => node.target.join(" "))
            .join(" | ")}`,
      );
    })),
  );
  // Tab visits every control of the part and shows where it is.
  const controls = await part.evaluate((root) => {
    const seen = new Set();
    const list = [
      ...root.querySelectorAll(
        "a[href],button,input,select,textarea,summary,[tabindex='0']",
      ),
    ].filter((element) => {
      if (
        !element.checkVisibility() ||
        element.disabled ||
        element.tabIndex < 0
      )
        return false;
      // One stop per group of choices.
      if (element.type !== "radio") return true;
      return !seen.has(element.name) && seen.add(element.name);
    });
    window.awaited = new Set(list);
    window.unmarked = [];
    window.arrived = (event) => {
      const element = event.composedPath()[0];
      if (!window.awaited.delete(element)) {
        if (element.type === "radio")
          for (const one of window.awaited)
            if (one.name === element.name) window.awaited.delete(one);
      }
      const style = getComputedStyle(element);
      if (
        root.contains(element) &&
        style.outlineStyle === "none" &&
        style.boxShadow === "none"
      )
        window.unmarked.push(element.outerHTML.slice(0, 120));
    };
    document.addEventListener("focusin", window.arrived, true);
    root.setAttribute("tabindex", "-1");
    root.focus();
    return list.length;
  });
  for (let step = 0; step < controls * 8 + 10; step++) {
    if (!(await page.evaluate(() => window.awaited.size))) break;
    await page.keyboard.press("Tab");
  }
  problems.push(
    ...(await part.evaluate((root) => {
      document.removeEventListener("focusin", window.arrived, true);
      root.removeAttribute("tabindex");
      return [
        ...[...window.awaited].map(
          (element) => `Tab never reaches ${element.outerHTML.slice(0, 120)}`,
        ),
        ...window.unmarked.map((element) => `shows no focus: ${element}`),
      ];
    })),
  );
  return problems;
}
/** Moves on with Tab until `target` has the focus. */
async function tabTo(page, target, label) {
  for (let step = 0; step < 120; step++) {
    if (
      await target
        .evaluate((element) => element.getRootNode().activeElement === element)
        .catch(() => false)
    )
      return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reaches ${label}`);
}

// 32. Every surface on a phone, in four languages: nothing runs off the screen or scrolls sideways, axe finds nothing and Tab
//     reaches every control. Then the whole purchase at the counter and in the shop with the keyboard alone.
await journey("portal-surfaces", "de-DE", async (shopper) => {
  const shop = shops.surfaces;
  const phone = { width: 375, height: 812 };
  const words = {
    "en-GB": {
      account: "My account",
      company: "Company purchasing",
      partner: "Partner portal",
      embed: "en",
    },
    "de-DE": {
      account: "Mein Konto",
      company: "Firmeneinkauf",
      partner: "Partnerportal",
      embed: "de",
    },
    "es-ES": {
      account: "Mi cuenta",
      company: "Compras de empresa",
      partner: "Portal de socios",
      embed: "es",
    },
    "fr-FR": {
      account: "Mon compte",
      company: "Achats d’entreprise",
      partner: "Portail partenaire",
      embed: "fr",
    },
  };
  const problems = [];
  const check = async (page, surface, locale, part) => {
    // Colours are judged as they stay, not while something fades in.
    await page.emulateMedia({ reducedMotion: "reduce" });
    for (const problem of await surfaceProblems(page, part))
      problems.push(`${surface} ${locale}: ${problem}`);
    await page.screenshot({
      path: path.join(screens, `surface-${surface}-${locale}.png`),
    });
  };
  const person = shop.people.buyer;
  await openAccount(shopper, shop, person);
  await shopper.setViewportSize(phone);
  const visit = async (page, address) => {
    await page.goto("about:blank");
    await page.goto(`${base}/?shop=${shop.id}&${address}`);
  };
  for (const [locale, word] of Object.entries(words)) {
    for (const surface of ["booking", "marketplace"]) {
      await visit(shopper, `language=${locale}#${surface}`);
      const main = shopper.getByRole("main");
      await main.locator(".vy-sf-directory .vy-sf-offer-flow").waitFor();
      await main.locator("input[type=datetime-local]").first().waitFor();
      await check(shopper, surface, locale, main);
    }
    await visit(shopper, `language=${locale}`);
    await shopper.locator(".shop-menu-button").click();
    await shopper
      .getByRole("button", { name: word.account, exact: true })
      .click();
    const account = shopper.getByRole("dialog");
    await account.locator(".vy-sf-entitlements").first().waitFor();
    await check(shopper, "account", locale, account);
    await account.getByRole("button", { name: word.company }).click();
    await account.locator(".vy-sf-entitlements").first().waitFor();
    await check(shopper, "company", locale, account);
    await account.getByRole("button", { name: word.partner }).click();
    await account.locator(".vy-sf-entitlement-row").first().waitFor();
    await check(shopper, "partner", locale, account);
  }
  await apart(async (reader) => {
    await reader.setViewportSize(phone);
    for (const [locale, word] of Object.entries(words)) {
      await reader.goto(shop.pages[word.embed]);
      const element = reader.locator("veyndo-commerce-flow");
      await element.locator("input[type=datetime-local]").first().waitFor();
      await check(
        reader,
        "embed",
        locale,
        element.locator(".vy-sf-offer-flow").first(),
      );
    }
  });
  await apart(async (staff) => {
    await signIn(staff, shop);
    await staff.setViewportSize(phone);
    for (const locale of Object.keys(words)) {
      await visit(staff, `language=${locale}&studio=pos#merchant`);
      const register = staff.locator(".pos-register");
      await register.locator("input[type=datetime-local]").first().waitFor();
      await check(staff, "counter", locale, register);
      await visit(
        staff,
        `language=${locale}&studio=modularCommerce&view=staff#merchant`,
      );
      const tasks = staff.getByRole("main");
      await tasks.locator("tbody tr").first().waitFor();
      await check(staff, "staff", locale, tasks);
    }
  });
  assert.deepEqual(problems, [], problems.join("\n"));

  // The keyboard alone: hold a time, take the offer and order it.
  const orders = () =>
    Number(
      stored(shop, "SELECT count(*) FROM orders WHERE tenant=:'shop';")[0][0],
    );
  const press = async (page, target, label) => {
    await tabTo(page, target, label);
    await page.keyboard.press("Enter");
  };
  const takeByKeyboard = async (page, offer, day) => {
    for (const [label, hour] of [
      ["Start", "09"],
      ["Ende", "11"],
    ]) {
      const field = offer.getByLabel(label);
      await tabTo(page, field, label);
      // Day and month are the same number and the hour is a morning one: their order and the clock follow the browser.
      await page.keyboard.type(`${day}${day}2027`);
      await page.keyboard.press("ArrowRight");
      await page.keyboard.type(`${hour}00a`);
      assert.equal(await field.inputValue(), `2027-${day}-${day}T${hour}:00`);
    }
    await press(
      page,
      offer.getByRole("button", { name: "Diese Zeit reservieren" }),
      "reserving",
    );
    await offer.getByText(/ist für dich reserviert/).waitFor();
    await press(
      page,
      offer.getByRole("button", { name: "In den Warenkorb", exact: true }),
      "taking the offer",
    );
  };
  const before = orders();
  await visit(shopper, "language=de-DE#booking");
  await takeByKeyboard(
    shopper,
    shopper.getByRole("region", { name: "Angebote", exact: true }),
    "07",
  );
  const checkout = shopper.getByRole("dialog", { name: "Zur Kasse" });
  await press(
    shopper,
    checkout.getByRole("button", { name: "Bestellung prüfen" }),
    "the review",
  );
  await press(
    shopper,
    checkout.getByRole("button", { name: /^Zahlungspflichtig bestellen/ }),
    "ordering",
  );
  await shopper
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  assert.equal(orders(), before + 1);
  await apart(async (staff) => {
    await signIn(staff, shop);
    await visit(staff, "language=de-DE&studio=pos#merchant");
    const offers = staff.getByRole("region", { name: "Angebote", exact: true });
    await offers.getByLabel("Start").waitFor();
    await takeByKeyboard(staff, offers, "08");
    const cash = staff.getByRole("textbox", { name: "Erhaltenes Bargeld" });
    await staff.getByText("Teil eines Angebots").first().waitFor();
    await tabTo(staff, cash, "the cash received");
    await staff.keyboard.type("500");
    await press(
      staff,
      staff.getByRole("button", { name: "Verkauf abschließen" }),
      "completing the sale",
    );
    await staff.getByRole("heading", { name: "Verkauf erfasst" }).waitFor();
  });
  assert.equal(orders(), before + 2);
});

// 33. The designer opens every surface of the business as a page: its built-in controls and the records its offers leave behind.
//     A person words the partner portal while the design of an AI waits; both reach the partner after the release.
await journey("surface-design", "de-DE", async (page) => {
  const shop = shops.designed;
  await signIn(page, shop);
  await page.evaluate(
    ([key, value]) => sessionStorage.setItem(key, value),
    [`veyndo-studio-environment:${shop.id}`, shop.stage],
  );
  const design = async (name) => {
    await page.goto("about:blank");
    await openArea(page, shop, "design");
    const scene = page
      .getByRole("article")
      .filter({ has: page.getByRole("heading", { name, exact: true }) });
    await page.locator(".visual-canvas-scene").first().waitFor();
    while (!(await scene.count()))
      await page.locator(".visual-canvas-paging button").last().click();
    await scene.getByText(`„${name}“ gestalten`).click();
    return page.locator(".designer-layout iframe").contentFrame();
  };
  const offer = "Hebebühne für einen Tag";
  const surfaces = {
    Kundenkonto: ["Bestellungen, Adressen und Zahlungsarten"],
    Firmenportal: ["Einkauf, Freigaben und Firmenbestellungen", offer],
    Partnerportal: ["Angebote, Bestellungen und Auszahlungen des Partners"],
    Buchung: [offer],
    Marktplatz: [offer],
    Kasse: [offer, "Produkte der Kasse"],
    "Mitarbeiter-App": ["Aufgaben des Tages"],
  };
  for (const [name, shown] of Object.entries(surfaces)) {
    const canvas = await design(name);
    for (const text of shown) await canvas.getByText(text).first().waitFor();
    await page.screenshot({ path: path.join(screens, `design-${name}.png`) });
  }

  // The person puts a heading of their own under the payouts.
  const staged = (route, data) =>
    api(page, shop, route, { method: "POST", data }, shop.stage);
  const portal = async () =>
    (
      await staged("/api/apps/site_builder/actions/editor_pages", {})
    ).elements.find(({ slug }) => slug === "layout-partner");
  const headings = (document) =>
    document.content.blocks.map(({ id, kind, text }) =>
      kind === "native" ? id : text["de-DE"],
    );
  const reads = (expected) =>
    eventually(
      page,
      portal,
      (saved) => saved && headings(saved).join() === expected.join(),
      `never saved: ${expected}`,
    );
  await design("Partnerportal");
  await page.getByRole("button", { name: "Einführung überspringen" }).click();
  await page.getByRole("tab", { name: "Bausteine" }).click();
  await page.getByRole("button", { name: /^Formatierter Text/ }).click();
  await page.getByRole("tab", { name: "Bearbeiten" }).click();
  const title = page.locator(".designer-block-properties").getByLabel("Titel");
  await title.fill("Fragen zur Auszahlung");
  const started = await reads(["payouts", "Fragen zur Auszahlung"]);
  // An AI answers with a design of the whole page; before anybody reads it, the person words the heading anew.
  const news = {
    id: "news",
    kind: "text",
    text: { "en-GB": "New payout day", "de-DE": "Neuer Zahltag" },
  };
  const proposed = await staged("/api/merchant/site/propose", {
    id: started.id,
    revision: started.revision,
    instruction: "Announce the new payout day",
    summary: "The new payout day comes first",
    fields: {
      content: { blocks: [news, ...[...started.content.blocks].reverse()] },
      theme: { ...started.theme, accent: "#224466" },
    },
  });
  await title.fill("Ruf uns an: 040 123");
  await reads(["payouts", "Ruf uns an: 040 123"]);
  const done = await staged("/api/merchant/site/apply", {
    taskId: proposed.variants[0].taskId,
    approve: true,
  });
  assert.deepEqual(done.merged[0].conflicts, []);
  const merged = await reads([
    "Neuer Zahltag",
    "Ruf uns an: 040 123",
    "payouts",
  ]);
  assert.equal(merged.theme.accent, "#224466");
  const canvas = await design("Partnerportal");
  for (const text of [
    "Neuer Zahltag",
    "Ruf uns an: 040 123",
    surfaces.Partnerportal[0],
  ])
    await canvas.getByText(text).first().waitFor();
  await page.screenshot({ path: path.join(screens, "design-merged.png") });

  const { changes } = await api(
    page,
    shop,
    `/api/environments/${shop.stage}/diff`,
  );
  await api(page, shop, `/api/environments/${shop.stage}/release`, {
    method: "POST",
    data: {
      approve: true,
      selections: changes
        .filter(({ key }) => key.includes("site_builder"))
        .map(({ key, digest }) => ({ key, digest })),
    },
  });
  await apart(async (partner) => {
    await openAccount(partner, shop, shop.people.buyer);
    const account = partner.getByRole("dialog");
    await account.getByRole("button", { name: "Partnerportal" }).click();
    await account.getByText("75,00 €").first().waitFor();
    const shown = await account
      .locator("[data-block-id]")
      .evaluateAll((all) => all.map((one) => one.dataset.blockId));
    assert.deepEqual(
      shown,
      merged.content.blocks.map(({ id }) => id),
    );
    for (const text of ["Neuer Zahltag", "Ruf uns an: 040 123"])
      await account.getByRole("heading", { name: text }).waitFor();
    await partner.screenshot({
      path: path.join(screens, "designed-partner-portal.png"),
    });
  });
});

// 34. The interface patterns a business calls for in the Studio: prices, free rooms per day, bookings and usage are the
//     stored ones, and a pattern without records says so.
await journey("interface-patterns", "de-DE", async (page) => {
  const shop = shops.patterns;
  await signIn(page, shop);
  await openArea(page, shop, "modularCommerce");
  await page
    .locator("select")
    .filter({ has: page.locator('option[value="studio-day"]') })
    .first()
    .selectOption("studio-day");
  await page.getByRole("button", { name: "TaskSpec-Plan erzeugen" }).click();
  const surface = page.getByTestId("pattern-surface-renderer");
  const pattern = (id) => surface.locator(`[data-pattern-id="${id}"]`);
  await surface.waitFor();

  await pattern("price_breakdown")
    .getByText(priceOf(shop, ["bag", "coat", "shirt"]))
    .first()
    .waitFor();
  const days = await page.evaluate(() =>
    Array.from({ length: 14 }, (_, offset) => {
      const start = new Date();
      start.setHours(0, 0, 0, 0);
      start.setDate(start.getDate() + offset);
      const end = new Date(start);
      end.setDate(end.getDate() + 1);
      return { start: start / 1000, end: end / 1000 };
    }),
  );
  const free = days.map((day) => freeRooms(shop, day));
  assert.ok(
    new Set(free).size > 1,
    "The fixture books a room in this fortnight",
  );
  // Tomorrow has two bookings, one after the other: they take one room, not two.
  assert.equal(free[1], "2 von 3 frei");
  await pattern("availability_calendar").getByText(free[0]).first().waitFor();
  assert.deepEqual(
    (await pattern("availability_calendar").innerText()).match(
      /\d+ von \d+ frei/g,
    ),
    free,
  );
  assert.equal(
    await pattern("resource_planner").getByRole("listitem").count(),
    stored(
      shop,
      "SELECT id FROM capacity_allocations WHERE tenant=:'shop' AND state<>'released';",
    ).length,
  );
  const [[units, unit, billed]] = stored(
    shop,
    `SELECT sum(m.quantity), m.meter_unit, max(r.total_minor) FROM usage_measurements m
      JOIN usage_period_ratings r USING (tenant, subscription_id, period_key) WHERE m.tenant=:'shop' GROUP BY m.meter_unit;`,
  );
  await pattern("usage_meter")
    .getByText(`${units} ${unit}`, { exact: true })
    .waitFor();
  await pattern("usage_meter")
    .getByText(euro(billed / 100), { exact: true })
    .waitFor();
  await pattern("quote_review")
    .getByText("Es wurde noch kein Angebot angefragt.")
    .waitFor();
  // A quote carries the published price and the tax it contains.
  await pattern("alternative_picker")
    .getByRole("button", { name: "Angebot anfragen" })
    .click();
  await pattern("quote_review")
    .getByText(priceOf(shop, ["bag", "coat", "shirt"]))
    .first()
    .waitFor();
  // The agreement about electricity was quoted as well, for an offer of its own.
  const quotes = stored(
    shop,
    "SELECT total_minor, valuation_output->'taxBreakdown'->0->>'taxMinor' FROM kernel_quotes WHERE tenant=:'shop' AND offer_id LIKE 'offer:studio-day@%';",
  );
  assert.equal(quotes.length, 1, "One request, one quote");
  const [[quoted, tax]] = quotes;
  assert.equal(euro(quoted / 100), priceOf(shop, ["bag", "coat", "shirt"]));
  assert.equal(Number(tax), Math.round((quoted * 19) / 119));
  // Every kind of task the server plans for this business has a view.
  assert.equal(
    await surface
      .getByText(/^Für diese Aufgabenarten gibt es keine Ansicht/)
      .count(),
    0,
  );
});

// Deployed read-mostly: storefront browsing up to the checkout review; nothing is ordered.
await journey(
  "deployed-storefront-cart",
  "de-DE",
  async (page) => {
    const shop = shops.deployed;
    await page.goto(`${base}/?shop=${shop.id}`);
    await declineOptionalTracking(page);
    const collection = page
      .getByRole("navigation", { name: "Kollektion" })
      .first();
    await collection.getByRole("button").first().waitFor();
    await page.getByRole("link", { name: "Produkt ansehen" }).first().click();
    await page.getByRole("heading", { level: 1 }).waitFor();
    await page.getByRole("button", { name: "In den Warenkorb" }).click();
    const checkout = page.getByRole("dialog", { name: "Zur Kasse" });
    await checkout
      .getByRole("heading", { name: /^Deine Bestellung 1/ })
      .waitFor();
    await checkout.getByText("Gesamt", { exact: true }).waitFor();
  },
  { deployed: true },
);

// Deployed read-mostly: Studio sign-in and the main merchant areas, read through the API.
await journey(
  "deployed-studio-areas",
  "de-DE",
  async (page) => {
    const shop = shops.deployed;
    await signIn(page, shop);
    for (const [area, heading] of [
      ["productData", "Produkte"],
      ["automation", "Regeln & Flows"],
      ["pos", "Kasse"],
      ["developers", "App Studio"],
      ["environments", "Staging & Veröffentlichungen"],
      ["commerce", "Einstellungen"],
    ]) {
      await openArea(page, shop, area);
      await page.getByRole("heading", { name: heading, level: 1 }).waitFor();
    }
    const products = await api(page, shop, "/api/merchant/products");
    assert.ok(products.elements.length > 0, "The shop lists its products");
    await api(page, shop, "/api/merchant/orders");
  },
  { deployed: true },
);

await browser.close();
if (failures.length) {
  console.error("FAILED journeys:", failures.join(", "));
  process.exit(1);
}
