/** One guest buys an offer of an unknown business in Chromium, found by the words of its brief; scripts/unknown_models.py measures the order in PostgreSQL. */
import assert from "node:assert/strict";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const given = JSON.parse(process.env.UNKNOWN_MODEL_PURCHASE);
assert.match(
  given.base,
  /^http:\/\/127\.0\.0\.1:\d+$/,
  "The purchase runs on loopback",
);
const words = new RegExp(
  given.offer.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
  "i",
);
const browser = await chromium.launch();
const page = await (
  await browser.newContext({
    locale: "en-GB",
    viewport: { width: 1360, height: 960 },
  })
).newPage();
page.setDefaultTimeout(given.patience ?? 15000);
const refused = [];
page.on("response", async (response) => {
  const route = new URL(response.url()).pathname;
  if (response.status() < 400 || !route.startsWith("/store-api/")) return;
  refused.push({
    route,
    status: response.status(),
    text: (await response.text().catch(() => "")).slice(0, 400),
  });
});

const checkout = page.getByRole("dialog", { name: "Checkout" });
const press = (scope, name) =>
  scope.getByRole("button", { name }).first().click();
/** What a visitor does, in order; the result names the step that did not work. */
const steps = {
  async "open the shop"() {
    await page.goto(`${given.base}/?shop=${given.shop}&language=en-GB`);
    const decline = page.getByRole("button", { name: "Reject optional" });
    await decline.click({ timeout: 10000 }).catch(() => {});
  },
  async "find the offer"() {
    await page.getByRole("link", { name: words }).first().click();
    await page.getByRole("heading", { name: words }).first().waitFor();
  },
  async "fill the offer"() {
    for (const { label, value } of given.choices ?? []) {
      const field = page.getByLabel(label).first();
      const tag = await field.evaluate((element) => element.tagName);
      if (tag === "SELECT") await field.selectOption({ label: value });
      else await field.fill(value);
    }
    if (given.quantity > 1) {
      const quantity = page
        .getByRole("spinbutton", { name: /^Quantity/ })
        .first();
      await quantity.fill(String(given.quantity));
      await quantity.blur();
    }
  },
  async "add it to the cart"() {
    await press(page, "Add to cart");
    await checkout.waitFor();
  },
  async "enter the buyer"() {
    for (const [label, value] of [
      ["Email", "buyer@example.test"],
      ["First name", "Synthetic"],
      ["Last name", "Buyer"],
      ["Street and house number", "Fixture Street 1"],
      ["Postal code", "10115"],
      ["City", "Berlin"],
    ])
      await checkout.getByRole("textbox", { name: label }).first().fill(value);
  },
  async "review the order"() {
    await press(checkout, "Review order");
  },
  async "place the order"() {
    const order = checkout.getByRole("button", {
      name: /^Order with obligation to pay/,
    });
    result.button = await order.first().innerText();
    await order.first().click();
    await page
      .getByRole("heading", { name: "A little something to look forward to." })
      .waitFor();
  },
};
const result = { stuckAt: null, button: null, refused };
for (const [name, step] of Object.entries(steps)) {
  try {
    await step();
  } catch (error) {
    result.stuckAt = name;
    result.error = String(error.message).split("\n")[0];
    break;
  }
}
await page.screenshot({
  path: path.join(given.screens, `${given.name}.png`),
  fullPage: true,
});
await browser.close();
console.log(JSON.stringify(result));
