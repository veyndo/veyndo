/** One guest buys the combined offer of an imported business on its page in Chromium; started by scripts/business_package.py, which measures the order. */
import assert from "node:assert/strict";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const given = JSON.parse(process.env.PACKAGE_PURCHASE);
assert.match(
  given.base,
  /^http:\/\/127\.0\.0\.1:\d+$/,
  "The purchase runs on loopback",
);
const amount = new Intl.NumberFormat("de-DE", {
  style: "currency",
  currency: "EUR",
}).format(given.price);
const browser = await chromium.launch();
const page = await (
  await browser.newContext({
    locale: "de-DE",
    viewport: { width: 1280, height: 960 },
  })
).newPage();
page.setDefaultTimeout(30_000);
const screen = (name) =>
  page.screenshot({
    path: path.join(given.screens, `${name}.png`),
    fullPage: true,
  });
const placed = new Promise((resolve) =>
  page.on("response", async (response) => {
    if (
      response.url().endsWith("/store-api/checkout/order") &&
      response.request().method() === "POST" &&
      response.ok()
    )
      resolve((await response.json()).id);
  }),
);
try {
  await page.goto(`${given.base}/?shop=${given.shop}#page/${given.page}`);
  await page
    .getByRole("button", { name: "Optionales ablehnen" })
    .click({ timeout: 10_000 })
    .catch(() => {});
  const offer = page.locator("main article");
  await offer.getByLabel("Start").fill(`${given.day}T09:00`);
  await offer.getByLabel("Ende").fill(`${given.day}T17:00`);
  await offer.getByRole("button", { name: "Zeitfenster reservieren" }).click();
  await offer.getByText(/ist für dich reserviert/).waitFor();
  await screen("offer");
  await offer.getByRole("button", { name: "In den Warenkorb" }).click();
  const bag = page.getByRole("dialog", { name: "Zur Kasse" });
  await bag.getByText(amount).first().waitFor();
  for (const [label, value] of [
    ["E-Mail", "buyer@example.test"],
    ["Vorname", "Synthetic"],
    ["Nachname", "Buyer"],
    ["Straße und Hausnummer", "Fixture Street 1"],
    ["Postleitzahl", "10115"],
    ["Ort", "Berlin"],
  ])
    await bag.getByRole("textbox", { name: label }).first().fill(value);
  await bag.getByRole("button", { name: "Bestellung prüfen" }).click();
  await screen("checkout");
  const order = bag.getByRole("button", { name: /^Zahlungspflichtig bestellen/ });
  const button = await order.first().innerText();
  await order.first().click();
  await page
    .getByRole("heading", { name: "Vorfreude steht dir gut." })
    .waitFor();
  console.log(JSON.stringify({ order: await placed, button, amount }));
} catch (error) {
  await screen("failed");
  throw error;
} finally {
  await browser.close();
}
