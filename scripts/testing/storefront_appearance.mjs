/** Measures the storefront, its offers and the shop designer in Chromium at desktop, tablet and phone width; started by scripts/storefront_appearance.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const { base, atelier, bodega } = JSON.parse(
  readFileSync(process.env.LOOK_FIXTURE, "utf8"),
);
assert.match(base, /^https:\/\/127\.0\.0\.1:\d+$/, "Measured on loopback");
const only = (process.env.LOOK_ONLY ?? "").split(",").filter(Boolean);
const DESKTOP = { width: 1440, height: 1000 };
const PHONE = { width: 390, height: 844 };
const NAME = "Nord Atelier GmbH";
const browser = await chromium.launch();
const failed = [];

/** One named check with a page of its own; a failure keeps its screenshot and the others still run. */
async function check(name, options, steps) {
  if (only.length && !only.some((word) => name.includes(word))) return;
  const {
    size = DESKTOP,
    locale = "en-GB",
    stored = "en-GB",
    motion = "reduce",
  } = options;
  const context = await browser.newContext({
    locale,
    viewport: size,
    ignoreHTTPSErrors: true,
    reducedMotion: motion,
  });
  if (stored)
    await context.addInitScript(
      (value) => localStorage.setItem("rac-locale", value),
      stored,
    );
  const page = await context.newPage();
  page.setDefaultTimeout(20_000);
  const picture = (file) =>
    page
      .screenshot({ path: path.join(process.env.LOOK_ARTIFACTS, file) })
      .catch(() => {});
  try {
    await steps(page, (part) => picture(`${name}-${part}.png`));
    await picture(`${name}.png`);
    console.log("PASS", name);
  } catch (error) {
    failed.push(name);
    console.error("FAIL", name, "\n ", error.message.split("\n").join("\n  "));
    await picture(`${name}-failed.png`);
  } finally {
    await context.close();
  }
}

const api = async (page, path, body, { shop = atelier.id, method } = {}) => {
  const answer = await page.request.fetch(base + path, {
    method: method ?? (body ? "POST" : "GET"),
    headers: { "x-tenant": shop, Authorization: atelier.token },
    ...(body ? { data: body } : {}),
  });
  assert.ok(answer.ok(), `${path}: ${answer.status()} ${await answer.text()}`);
  return answer.json();
};

async function storefront(
  page,
  hash = "",
  { shop = atelier.id, route = "/" } = {},
) {
  await page.goto(`${base}${route}?shop=${shop}${hash}`);
  const banner = page.locator(".privacy-banner, [role=dialog]").first();
  await page
    .getByRole("button", {
      name: /^(Reject optional|Optionales ablehnen|Rechazar opcionales|Refuser le facultatif)/,
    })
    .first()
    .click({ timeout: 8000 })
    .catch(() => {});
  await banner.waitFor({ state: "hidden", timeout: 3000 }).catch(() => {});
}

/** Boxes of all visible elements, with their text. */
const boxes = (locator) =>
  locator.evaluateAll((nodes) =>
    nodes
      .map((node) => {
        const r = node.getBoundingClientRect();
        return {
          text: (node.textContent ?? "").trim().replace(/\s+/g, " "),
          x: r.x,
          y: r.y,
          width: r.width,
          height: r.height,
          right: r.right,
          bottom: r.bottom,
        };
      })
      .filter((box) => box.width > 0 && box.height > 0),
  );

/** How many lines the text of each element takes. */
const lines = (locator) =>
  locator.evaluateAll((nodes) =>
    nodes
      .filter((node) => node.getClientRects().length)
      .map((node) => {
        const range = document.createRange();
        range.selectNodeContents(node);
        const rows = new Set(
          [...range.getClientRects()]
            .filter((r) => r.width > 1)
            .map((r) => Math.round((r.top + r.bottom) / 2 / 12)),
        );
        return {
          text: node.textContent.trim().replace(/\s+/g, " "),
          rows: rows.size,
        };
      }),
  );
const broken = (list) =>
  list.filter((one) => one.rows > 1).map((one) => one.text);

/** Pairs of boxes that share more than a pixel in both directions, by their position in the list. */
const overlapping = (list) =>
  list.flatMap((a, i) =>
    list
      .slice(i + 1)
      .filter(
        (b) =>
          Math.min(a.right, b.right) - Math.max(a.x, b.x) > 1 &&
          Math.min(a.bottom, b.bottom) - Math.max(a.y, b.y) > 1,
      )
      .map((b) => `${i} and ${list.indexOf(b)}`),
  );

/** No page scrolls sideways. */
async function contained(page, what) {
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  assert.ok(wide <= 0, `${what} scrolls sideways by ${wide} px`);
}

async function signIn(page) {
  await page.goto(`${base}/?shop=${atelier.id}#merchant`);
  const email = page.getByRole("textbox", { name: "Email" });
  const inside = page.getByRole("button", { name: "Sign out" });
  await email.or(inside).first().waitFor();
  if (await inside.isVisible()) return;
  await email.fill(atelier.login.email);
  await page
    .getByRole("textbox", { name: /^Password/ })
    .fill(atelier.login.password);
  await page
    .getByRole("button", { name: "Sign in", exact: true })
    .last()
    .click();
  await page.getByRole("button", { name: "Sign out" }).waitFor();
}

/** The shop designer in the private sandbox, with one page open and the panel of a mode beside it. */
async function designer(page, title, mode) {
  await page.addInitScript(() =>
    localStorage.setItem("veyndo.designer.coach.v1", "done"),
  );
  await signIn(page);
  await page.goto(`${base}/?shop=${atelier.id}&studio=design#merchant`);
  await page
    .getByRole("combobox", { name: "Staging & releases" })
    .selectOption(atelier.sandbox);
  const pages = page.getByRole("button", { name: "Pages & sections" });
  await pages.click();
  if (title) {
    await page
      .getByRole("navigation", { name: "Pages" })
      .getByRole("button", { name: title })
      .first()
      .click();
    await page
      .frameLocator(".designer-canvas iframe")
      .locator(".site-section")
      .first()
      .waitFor();
  }
  await pages.click();
  if (mode) {
    const modes = page.getByRole("tablist").first();
    if (!(await modes.isVisible()))
      await page.getByRole("button", { name: "Properties" }).click();
    await page.getByRole("tab", { name: mode }).click();
  }
  return {
    canvas: page.frameLocator(".designer-canvas iframe"),
    panel: page.locator(".designer-panel-scroll"),
  };
}

const site = "/api/apps/site_builder/";
const words = (text) => ({ "en-GB": text });
const pageFields = (slug, title, blocks, more = {}) => ({
  channel: "default",
  slug,
  title: words(title),
  kind: "page",
  status: "published",
  starts_at: null,
  content: { blocks },
  theme: {},
  seo: null,
  author: null,
  category: null,
  ...more,
});
const LONG = "The coat I reach for on every single cold and rainy morning.";

/** The pages of the shop: three from the templates of the designer, created in its panel, and two written over the API; all are released. */
async function prepare() {
  const context = await browser.newContext({
    locale: "en-GB",
    viewport: DESKTOP,
    ignoreHTTPSErrors: true,
  });
  await context.addInitScript(() =>
    localStorage.setItem("rac-locale", "en-GB"),
  );
  const page = await context.newPage();
  page.setDefaultTimeout(30_000);
  const sandbox = { shop: atelier.sandbox };
  const list = async () =>
    (await api(page, `${site}entities/pages?limit=50`, undefined, sandbox))
      .elements;
  if ((await list()).length) return context.close();
  const save = (id, revision, fields) =>
    api(page, `${site}actions/save_page`, { id, revision, fields }, sandbox);
  const opening = (text) => ({
    id: "opening",
    kind: "hero",
    text: words(text),
    image: "/media/demo/fashion/coat.webp",
    link: { kind: "product", target: "coat", label: words("See the coat") },
  });
  const rest = [
    {
      id: "sidebyside",
      kind: "columns",
      cells: [
        {
          id: "left",
          span: { base: 3 },
          blocks: [{ id: "voice", kind: "text", text: words(LONG) }],
        },
        {
          id: "right",
          span: { base: 3 },
          blocks: [{ id: "craft", kind: "text", text: words("Made slowly") }],
        },
      ],
    },
    {
      id: "favourites",
      kind: "products",
      text: words("Winter favourites"),
      products: ["knit", "scarf", "blazer"],
      productMode: "selected",
    },
  ];
  await save(
    "atelier",
    0,
    pageFields("our-atelier", "Our atelier", [
      opening("The winter collection is here"),
      ...rest,
    ]),
  );
  await save(
    "atelier",
    1,
    pageFields("our-atelier", "Our atelier", [
      opening("The spring collection is here"),
      ...rest,
    ]),
  );
  for (const template of [
    "Product launch",
    "Brand story",
    "Lookbook",
    "Seasonal campaign",
  ]) {
    const { panel } = await designer(page, "Our atelier", "Elements");
    await panel
      .locator(".is-experience")
      .filter({ has: page.getByText(template, { exact: true }) })
      .click();
    await page
      .frameLocator(".designer-canvas iframe")
      .locator("[class*=cine-]")
      .first()
      .waitFor();
  }
  for (const made of await list()) {
    const fields = made.fields ?? made.data ?? made;
    if (fields.status === "published") continue;
    const { id, revision, updatedAt, ...own } = {
      ...fields,
      id: made.id,
      revision: made.revision,
    };
    const slug = own.title["en-GB"].toLowerCase().replaceAll(" ", "-");
    // A movement the quality checks warn about, on a section that has no text of its own.
    if (slug === "seasonal-campaign")
      own.content.blocks.find((block) => block.kind === "part").style = {
        base: {
          scroll: { start: 0, end: 40, from: { x: -400, opacity: 0 }, to: {} },
        },
      };
    await save(id, revision, { ...own, slug, status: "published" });
  }
  const { changes } = await api(
    page,
    `/api/environments/${atelier.sandbox}/diff`,
  );
  await api(page, `/api/environments/${atelier.sandbox}/release`, {
    approve: true,
    selections: changes.map(({ key, digest }) => ({ key, digest })),
  });
  await context.close();
}
await prepare();

// The header of a shop with an offer page, two currencies and a business account.
for (const [part, size] of [
  ["wide", { width: 1920, height: 1000 }],
  ["desktop", DESKTOP],
  ["laptop", { width: 1280, height: 900 }],
  ["tablet", { width: 768, height: 1000 }],
  ["phone", PHONE],
])
  await check(`header-${part}`, { size }, async (page) => {
    await storefront(page);
    await page.locator(".shop-brand", { hasText: NAME }).waitFor();
    await contained(page, "The storefront");
    if (part === "phone") {
      const cut = await page
        .locator(".shop-brand")
        .evaluate((node) => node.scrollWidth - node.clientWidth);
      assert.ok(cut <= 0, `The name of the shop is cut by ${cut} px`);
      await page
        .getByRole("button", { name: "Open menu" })
        .or(page.locator(".shop-menu-button"))
        .first()
        .click();
    }
    await page.locator(".shop-currency-picker select").waitFor();
    await page
      .getByRole("link", { name: "Offers", exact: true })
      .first()
      .waitFor();
    assert.deepEqual(
      broken(
        await lines(
          page.locator(
            ".shop-brand, .shop-nav nav > *, .shop-nav .shop-text-button",
          ),
        ),
      ),
      [],
      "Every entry of the header stands on one line",
    );
    const entries = await boxes(
      page.locator(
        part === "phone"
          ? ".shop-nav nav > *, .shop-nav select, .shop-nav .shop-text-button"
          : ".shop-brand, .shop-nav nav > *, .shop-nav select, .shop-nav .shop-text-button, .shop-bag-button",
      ),
    );
    assert.deepEqual(
      overlapping(entries),
      [],
      "No entry of the header covers another one",
    );
    assert.deepEqual(
      await page
        .locator(".shop-nav select")
        .evaluateAll((nodes) =>
          nodes.map((node) => getComputedStyle(node).textOverflow),
        ),
      ["ellipsis", "ellipsis"],
      "A name that is too long for a picker ends in an ellipsis",
    );
    const [select] = await boxes(page.locator(".shop-currency-picker select"));
    const [label] = await boxes(page.locator(".shop-currency-picker"));
    assert.ok(
      label.height <= select.height + 2,
      `The name of the currency field is for screen readers: ${label.height} px beside ${select.height} px`,
    );
    if (part !== "phone") {
      const [header] = await boxes(page.locator(".shop-nav"));
      assert.ok(header.height <= 160, `The header is ${header.height} px high`);
      const [brand] = await boxes(page.locator(".shop-brand"));
      const [bag] = await boxes(page.locator(".shop-bag-button"));
      assert.ok(
        Math.abs(brand.y + brand.height / 2 - bag.y - bag.height / 2) < 12,
        "The name of the shop and the cart share a row",
      );
    }
  });

/** The customer account of the buyer, at one of its pages. */
async function account(page, title, address = `/?shop=${atelier.id}`) {
  await page.addInitScript(
    ([shop, session]) => localStorage.setItem(`rac-customer:${shop}`, session),
    [atelier.id, atelier.buyer.session],
  );
  await page.goto(base + address);
  await page
    .getByRole("button", {
      name: /^(Reject optional|Optionales ablehnen)/,
    })
    .first()
    .click({ timeout: 8000 })
    .catch(() => {});
  const dialog = page.locator("dialog.customer-account");
  if (!(await dialog.isVisible())) {
    const menu = page.locator(".shop-menu-button");
    if (await menu.isVisible()) await menu.click();
    await page
      .getByRole("button", { name: /^(My account|Mein Konto)$/ })
      .click();
  }
  await dialog.locator(".account-sidebar").getByText(title).first().click();
  return dialog;
}
for (const [part, options, addresses, agents] of [
  ["desktop", {}, "Addresses", "Personal agents"],
  ["phone", { size: PHONE }, "Addresses", "Personal agents"],
  [
    "phone-german",
    { size: PHONE, stored: "de-DE" },
    "Adressen",
    "Persönliche Agenten",
  ],
]) {
  await check(`account-addresses-${part}`, options, async (page) => {
    const dialog = await account(page, addresses);
    const main = dialog
      .locator("article")
      .filter({ has: page.locator(".customer-address-badges span") });
    await main.nth(1).waitFor();
    await main.first().scrollIntoViewIfNeeded();
    for (const i of [0, 1]) {
      const [address] = await boxes(main.nth(i).locator("address"));
      const [hint] = await boxes(
        main.nth(i).locator(".customer-address-badges"),
      );
      const gap = address.y - hint.bottom;
      assert.ok(gap >= 8, `${gap} px between the hint and the address`);
    }
  });

  await check(`account-agent-${part}`, options, async (page) => {
    const asked = await page.request.get(base + atelier.buyer.ask, {
      headers: { "x-tenant": atelier.id },
      maxRedirects: 0,
    });
    const dialog = await account(page, agents, asked.headers().location);
    const choices = dialog.locator(".agent-link-consent fieldset label");
    await choices.nth(7).waitFor();
    await choices.nth(5).scrollIntoViewIfNeeded();
    const limits = dialog.locator(".agent-link-controls > label");
    for (const limit of [0, 1, 2]) {
      const [field] = await boxes(limits.nth(limit).locator("input, select"));
      const start = await limits.nth(limit).evaluate((node) => {
        const range = document.createRange();
        range.selectNodeContents(node.firstChild);
        return range.getBoundingClientRect().x;
      });
      assert.ok(
        Math.abs(start - field.x) <= 2,
        `The label of limit ${limit} starts ${start - field.x} px beside its field`,
      );
    }
    const marks = await boxes(choices.locator("input"));
    const texts = await choices.evaluateAll((nodes) =>
      nodes.map((node) => {
        const range = document.createRange();
        range.selectNodeContents(node.lastChild);
        const r = range.getBoundingClientRect();
        return { x: r.x, y: r.y, bottom: r.bottom };
      }),
    );
    assert.equal(marks.length, 8, "Five permissions and three ways to approve");
    marks.forEach((mark, i) => {
      assert.ok(
        Math.abs(mark.x - marks[0].x) <= 1 &&
          Math.abs(texts[i].x - texts[0].x) <= 1,
        `Choice ${i} shares its columns with the first one`,
      );
      assert.ok(
        texts[i].x >= mark.right && mark.width <= 24,
        `Choice ${i} has its mark in front of its text`,
      );
    });
  });
}

await check("header-name-is-read-again", {}, async (page) => {
  let asked = 0;
  await page.route("**/store-api/company", (route) =>
    asked++
      ? route.continue()
      : route.fulfill({
          status: 429,
          contentType: "application/json",
          body: JSON.stringify({ errors: [{ detail: "Too many requests" }] }),
        }),
  );
  await storefront(page);
  await page.locator(".shop-brand", { hasText: NAME }).waitFor();
  assert.ok(asked >= 2, `The name was requested ${asked} times`);
});

for (const [part, size] of [
  ["desktop", DESKTOP],
  ["phone", PHONE],
])
  await check(`collection-${part}`, { size }, async (page) => {
    await storefront(page);
    const nav = page.locator(".shop-category-navigation");
    await nav.getByRole("button", { name: "Archive sale" }).waitFor();
    await nav.scrollIntoViewIfNeeded();
    const buttons = await boxes(nav.locator("button"));
    const rows = Map.groupBy(buttons, (box) => Math.round(box.y / 10));
    assert.ok(rows.size > 1, "The categories need more than one row");
    const [field] = await boxes(page.locator(".shop-filters input").first());
    assert.ok(
      field.height <= 56,
      `The search field is ${field.height} px high`,
    );
    for (const row of rows.values())
      row
        .slice(1)
        .forEach((box, i) =>
          assert.ok(
            box.x - row[i].right <= 14,
            `${box.x - row[i].right} px between ${row[i].text} and ${box.text}`,
          ),
        );
    await contained(page, "The collection");
  });

for (const [part, size] of [
  ["desktop", DESKTOP],
  ["phone", PHONE],
])
  await check(`colours-${part}`, { size }, async (page) => {
    await storefront(page, "", { route: "/products/stool" });
    const choice = page.getByRole("group", { name: /^Colou?r/ });
    await choice.getByRole("button").first().waitFor();
    const options = await choice.getByRole("button").evaluateAll((nodes) =>
      nodes.map((node) => {
        const dot = node.querySelector(".vy-sf-swatch");
        return {
          name: node.textContent.trim(),
          colour: dot && getComputedStyle(dot).backgroundColor,
          around: getComputedStyle(node).backgroundColor,
        };
      }),
    );
    assert.deepEqual(options.map((o) => o.name).sort(), [
      "Camel",
      "Nebula",
      "Oak",
      "Ocean",
    ]);
    const known = options.filter((o) => o.colour);
    assert.deepEqual(
      known.map((o) => o.name).sort(),
      ["Camel", "Oak", "Ocean"],
      "Dots stand for known colours only",
    );
    assert.equal(
      new Set(known.map((o) => o.colour)).size,
      3,
      JSON.stringify(options),
    );
    for (const option of known)
      assert.notEqual(
        option.colour,
        option.around,
        `${option.name} looks empty`,
      );
  });

await check("cart-click-while-recalculating", {}, async (page) => {
  await storefront(page, "", { route: "/products/coat" });
  const add = page.getByRole("button", { name: "Add to cart" });
  await add.waitFor();
  await page.route("**/store-api/checkout/currency", async (route) => {
    await new Promise((next) => setTimeout(next, 1500));
    await route.continue();
  });
  await page.locator(".shop-currency-picker select").selectOption("USD");
  await add.click();
  await page.waitForTimeout(150);
  assert.equal(
    await page.locator(".vy-sf-buy button").getAttribute("aria-busy"),
    "true",
    "The button shows that the click is on its way",
  );
  const checkout = page.getByRole("dialog", { name: "Checkout" });
  await checkout.waitFor({ timeout: 10_000 });
  await checkout.getByText("US$").or(checkout.getByText("$")).first().waitFor();
  assert.equal(await page.locator(".shop-bag-button b").textContent(), "1");
});

await check("cart-click-before-the-cart", {}, async (page) => {
  await page.route("**/store-api/checkout/cart", async (route) => {
    if (route.request().method() !== "PUT")
      await new Promise((next) => setTimeout(next, 2500));
    await route.continue();
  });
  await page.goto(`${base}/products/coat?shop=${atelier.id}`);
  await page.getByRole("button", { name: "Add to cart" }).click();
  await page
    .getByRole("dialog", { name: "Checkout" })
    .waitFor({ timeout: 15_000 });
  assert.equal(await page.locator(".shop-bag-button b").textContent(), "1");
});

// The language of a first visit: what the browser asks for among the languages of the shop, else its main language.
for (const [part, options, shop, language, heading] of [
  ["english", { locale: "en-GB" }, atelier, "en-GB", "Collection"],
  ["american", { locale: "en-US" }, atelier, "en-GB", "Collection"],
  ["french", { locale: "fr-FR" }, atelier, "fr-FR", "Collection"],
  ["german-not-sold", { locale: "de-DE" }, bodega, "es-ES", "Colección"],
  ["japanese", { locale: "ja-JP" }, bodega, "es-ES", "Colección"],
  ["italian", { locale: "it-IT" }, bodega, "it-IT", "Colección"],
  [
    "chosen-before",
    { locale: "fr-FR", stored: "es-ES" },
    atelier,
    "es-ES",
    "Colección",
  ],
])
  await check(
    `language-${part}`,
    { stored: null, ...options },
    async (page) => {
      await page.goto(`${base}/?shop=${shop.id}`);
      const picker = page.locator(".shop-nav-settings select").first();
      await picker
        .locator(`option[value="${language}"]`)
        .waitFor({ state: "attached" });
      await page
        .getByRole("heading", { name: heading, exact: true })
        .first()
        .waitFor({ timeout: 8000 });
      assert.equal(await picker.inputValue(), language);
    },
  );

for (const width of [1440, 1024, 768, 390])
  await check(
    `footer-${width}`,
    { size: { width, height: 1000 } },
    async (page) => {
      await storefront(page);
      const footer = page.locator(".shop-footer");
      await footer.scrollIntoViewIfNeeded();
      const wide = await footer.evaluate(
        (node) => node.scrollWidth - node.clientWidth,
      );
      assert.ok(wide <= 0, `The footer is ${wide} px too wide`);
      assert.deepEqual(
        broken(await lines(footer.locator("strong, a, button"))),
        [],
        "No link of the footer is broken",
      );
      await contained(page, "The storefront");
    },
  );

await check("designer-footer", {}, async (page) => {
  const { canvas } = await designer(page, "Our atelier");
  for (const device of ["Desktop", "Tablet", "Mobile"]) {
    await page.getByRole("button", { name: device, exact: true }).click();
    await page.waitForTimeout(600);
    const footer = canvas.locator(".shop-footer");
    await footer.scrollIntoViewIfNeeded();
    const wide = await footer.evaluate(
      (node) => node.scrollWidth - node.clientWidth,
    );
    assert.ok(wide <= 0, `${device}: the footer is ${wide} px too wide`);
    assert.deepEqual(
      broken(await lines(footer.locator("strong, a, button"))),
      [],
      `${device}: no link of the footer is broken`,
    );
  }
});

for (const [part, size] of [
  ["desktop", DESKTOP],
  ["phone", PHONE],
])
  await check(`offer-${part}`, { size }, async (page) => {
    await storefront(page, "#booking/workshop-day");
    const offer = page.locator(".vy-sf-bundle").first();
    await offer.waitFor();
    await offer.scrollIntoViewIfNeeded();
    const badges = await offer.locator(".vy-sf-badge").allInnerTexts();
    // A part says what it means for the buyer, and nothing where its name or its price already does.
    assert.deepEqual(badges.sort(), ["Booked time", "On hire"]);
    await offer
      .getByText("20 kWh included per bill. After that, €0.38 per kWh.")
      .waitFor();
    const [time] = await boxes(page.locator("main input[type=datetime-local]"));
    const [order] = await boxes(
      offer.getByRole("button", { name: "Add to cart" }),
    );
    assert.ok(time.bottom < order.y, "The time stands before the button");
    const [list] = await boxes(offer.locator(".vy-sf-bundle-lines"));
    const prices = await boxes(offer.locator(".vy-sf-bundle-line > strong"));
    assert.equal(prices.length, 3);
    for (const price of [
      ...prices,
      ...(await boxes(offer.locator(".vy-sf-bundle-head > strong"))),
    ])
      assert.ok(
        list.right - price.right <= 2,
        `${price.text} ends ${list.right - price.right} px before the edge`,
      );
    await contained(page, "The offer");
  });

await check("page-lookbook", {}, async (page) => {
  await storefront(page, "#page/lookbook");
  const look = page.locator(".cine-hotspot").first();
  await look.locator("> button").scrollIntoViewIfNeeded();
  await look.locator("> button").click();
  const card = look.locator(".cine-hotspot-card");
  const [button, accent] = await Promise.all([
    card.getByRole("button", { name: "Add to cart" }).evaluate((node) => ({
      background: getComputedStyle(node).backgroundColor,
      radius: getComputedStyle(node).borderRadius,
      border: getComputedStyle(node).borderTopWidth,
    })),
    look
      .locator("> button")
      .evaluate((node) => getComputedStyle(node).backgroundColor),
  ]);
  assert.equal(
    button.background,
    accent,
    "The button of the card has the accent colour of the shop",
  );
  assert.equal(button.border, "0px");
});

for (const locale of ["en-GB", "de-DE"])
  await check(
    `page-lookbook-card-${locale}`,
    { size: PHONE, locale, stored: locale },
    async (page) => {
      await storefront(page, "#page/lookbook");
      const looks = page.locator(".cine-lookbook").first();
      const spots = looks.locator(".cine-hotspot");
      await spots.first().waitFor();
      for (let at = 0; at < (await spots.count()); at += 1) {
        const dot = spots.nth(at).locator("> button");
        await dot.scrollIntoViewIfNeeded();
        await dot.click();
        const covered = await spots
          .nth(at)
          .locator(".cine-hotspot-card")
          .evaluate((card) => {
            const box = card.getBoundingClientRect();
            const frame = card
              .closest(".cine-lookbook")
              .getBoundingClientRect();
            const over = new Set();
            for (let x = box.left + 6; x < box.right - 5; x += 4)
              for (let y = box.top + 6; y < box.bottom - 5; y += 4) {
                if (x <= frame.left || x >= frame.right) continue;
                if (y <= frame.top || y >= frame.bottom) continue;
                const top = document.elementFromPoint(x, y);
                if (top && !card.contains(top))
                  over.add(top.getAttribute("aria-label") ?? top.className);
              }
            return [...over];
          });
        assert.deepEqual(covered, [], "Nothing is drawn over an open card");
        await dot.click();
      }
    },
  );

await check("page-brand", {}, async (page) => {
  await storefront(page, "#page/our-story");
  const title = page.locator(".cine-parallax-title").first();
  await title.waitFor();
  const off = await title.evaluate((node) => {
    const range = document.createRange();
    range.selectNodeContents(node);
    const text = range.getBoundingClientRect();
    const frame = node.parentElement.getBoundingClientRect();
    return text.x + text.width / 2 - frame.x - frame.width / 2;
  });
  assert.ok(Math.abs(off) < 4, `The title is ${off} px off the middle`);
});

/** The colour of text and background of a button. */
const paint = (locator) =>
  locator.first().evaluate((node) => {
    const { color, backgroundColor } = getComputedStyle(node);
    return `${color} on ${backgroundColor}`;
  });
for (const [part, size] of [
  ["desktop", DESKTOP],
  ["phone", PHONE],
])
  await check(
    `page-motion-${part}`,
    { size, motion: "no-preference" },
    async (page) => {
      for (const slug of ["product-launch", "seasonal-campaign"]) {
        await storefront(page, `#page/${slug}`);
        await page.locator(".cine-hero").first().waitFor();
        await page.waitForTimeout(600);
        await contained(page, `The page ${slug} at rest`);
        await page.mouse.wheel(0, 500);
        await page.waitForTimeout(600);
        await contained(page, `The page ${slug} in motion`);
      }
    },
  );

await check("page-buttons", {}, async (page) => {
  await storefront(page, "#page/our-atelier");
  await page.locator(".site-cta").first().waitFor();
  const ordinary = await paint(page.locator(".site-cta"));
  await storefront(page, "#page/product-launch");
  await page.locator(".cine-hero .cine-cta").first().waitFor();
  assert.equal(await paint(page.locator(".cine-hero .cine-cta")), ordinary);
});

for (const title of ["Product launch", "Our story", "Lookbook"])
  await check(
    `designer-heights-${title.split(" ").at(-1).toLowerCase()}`,
    { motion: "no-preference" },
    async (page, picture) => {
      const { canvas } = await designer(page, title);
      const frame = page.locator(".designer-canvas iframe");
      await canvas.locator("[class*=cine-]").first().waitFor();
      for (const device of ["Desktop", "Mobile"]) {
        await page.getByRole("button", { name: device, exact: true }).click();
        await page.waitForTimeout(1200);
        const first = await frame.evaluate((node) => node.offsetHeight);
        await page.waitForTimeout(800);
        const height = await frame.evaluate((node) => node.offsetHeight);
        assert.equal(height, first, "The frame has stopped growing");
        assert.ok(
          height < 12_000,
          `${title} is ${height} px high on ${device}`,
        );
        const sections = await canvas
          .locator(
            ".cine-hero, .cine-parallax, .cine-spotlight, .cine-story-media",
          )
          .evaluateAll((nodes) => nodes.map((node) => node.offsetHeight));
        assert.ok(
          sections.every((one) => one > 200 && one <= 1000),
          `${device}: ${sections}`,
        );
        const faded = await canvas
          .locator(".site-section")
          .evaluateAll((nodes) =>
            nodes
              .map((node) => Number(getComputedStyle(node).opacity))
              .filter((opacity) => opacity < 1),
          );
        assert.deepEqual(faded, [], `${device}: every section is fully drawn`);
        await picture(device.toLowerCase());
      }
    },
  );

for (const [part, size] of [
  ["desktop", DESKTOP],
  ["phone", PHONE],
])
  await check(`designer-agent-${part}`, { size }, async (page) => {
    const { panel } = await designer(page, "Our atelier", "Agent");
    const modes = panel.locator(".designer-chat-modes label");
    await modes.first().scrollIntoViewIfNeeded();
    for (const radio of await boxes(modes.locator("input")))
      assert.ok(
        radio.width <= 20 && radio.height <= 20,
        `A radio button is ${radio.width} by ${radio.height} px`,
      );
    for (const label of await boxes(modes))
      assert.ok(label.height <= 48, `${label.text} takes ${label.height} px`);
    const more = panel.locator(".designer-alternatives");
    const open = () => more.evaluate((node) => node.open);
    assert.equal(
      await open(),
      false,
      "The alternatives are closed while a page is open",
    );
    await more.locator("> summary").click();
    assert.equal(await open(), true, "The first click opens them");
    await more.locator("> summary").click();
    assert.equal(await open(), false);
  });

/** The smallest contrast between a text and the colours its box is painted with. */
const contrast = (box, text) =>
  box.locator(text).evaluateAll((nodes) => {
    const pen = Object.assign(document.createElement("canvas"), {
      width: 1,
      height: 1,
    }).getContext("2d", { willReadFrequently: true });
    const channels = (colour) => {
      pen.fillStyle = colour;
      pen.fillRect(0, 0, 1, 1);
      return [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3);
    };
    const light = (colour) => {
      const [r, g, b] = channels(colour).map((value) => {
        const part = value / 255;
        return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    return Math.min(
      ...nodes.flatMap((node) => {
        const own = light(getComputedStyle(node).color);
        const stops = getComputedStyle(
          node.closest(".designer-design-references"),
        ).backgroundImage.match(/(rgba?|color)\([^)]*\)/g);
        if (stops.length < 2) return [0];
        return stops.map((stop) => {
          const under = light(stop);
          return (Math.max(own, under) + 0.05) / (Math.min(own, under) + 0.05);
        });
      }),
    );
  });
for (const theme of ["light", "dark"])
  await check(`designer-alternatives-${theme}`, {}, async (page) => {
    await page.addInitScript(
      (value) => localStorage.setItem("rac-studio-theme-v03", value),
      theme,
    );
    const { panel } = await designer(page, "Our atelier", "Agent");
    await panel.locator(".designer-alternatives > summary").click();
    const box = panel.locator(".designer-design-references");
    await box.scrollIntoViewIfNeeded();
    for (const text of ["h3", "p", ".designer-reference-url > span"]) {
      const found = await contrast(box, text);
      assert.ok(found >= 4.5, `${text} has a contrast of ${found}`);
    }
  });

await check("designer-layers", {}, async (page) => {
  const { panel } = await designer(page, "Our atelier", "Layers");
  const row = panel.getByRole("option", { name: /every single cold/ });
  await row.waitFor();
  await row.click();
  await page.getByRole("tab", { name: "Layers" }).click();
  const [left, wide] = await panel.evaluate((node) => [
    node.scrollLeft,
    node.scrollWidth - node.clientWidth,
  ]);
  assert.ok(wide <= 0, `The panel is ${wide} px too wide`);
  assert.equal(left, 0);
});

await check("designer-quality", {}, async (page) => {
  const { panel } = await designer(page, "Seasonal campaign", "Quality");
  const issues = panel.locator(".designer-quality li");
  await issues.first().waitFor();
  await panel.getByText("Large movement in").first().waitFor();
  const found = await issues.allInnerTexts();
  assert.deepEqual(
    found.filter((text) => /\b[a-z]+(_[a-z]+)*_\d+\b/.test(text)),
    [],
    "A section is named by its text or its type, not by its ID",
  );
});

await check("designer-search", {}, async (page) => {
  const { panel } = await designer(page, "Our atelier", "Elements");
  const field = panel.getByRole("searchbox");
  await field.fill("offer");
  assert.ok((await panel.locator(".designer-element-card").count()) > 0);
  const orphans = await panel.locator(".designer-palette").evaluate((node) =>
    [...node.querySelectorAll("h3")]
      .filter((heading) => {
        for (
          let next = heading.nextElementSibling;
          next && next.tagName !== "H3";
          next = next.nextElementSibling
        )
          if (next.querySelector(".designer-element-card")) return false;
        return true;
      })
      .map((heading) => heading.textContent),
  );
  assert.deepEqual(orphans, [], "Every heading has an element below it");
  assert.equal(await panel.locator(".designer-empty-copy").count(), 0);
  await field.fill("zzz");
  await panel.getByText("No element matches your search").waitFor();
});

await check("designer-versions", {}, async (page) => {
  const { panel } = await designer(page, "Our atelier", "History");
  await panel.locator(".designer-history > summary").click();
  const saved = await panel
    .locator(".designer-history article > small")
    .first()
    .textContent();
  assert.match(
    saved,
    /^\d{2}\/\d{2}\/\d{4}, \d{2}:\d{2}:\d{2} · Synthetic Owner$/,
    "A version names its time in the language of Studio and the person",
  );
  await panel
    .locator(".designer-history article details > summary")
    .last()
    .click();
  const before = panel
    .locator(".designer-version-compare:visible figure")
    .first();
  await before.scrollIntoViewIfNeeded();
  const inner = (await before.locator("iframe").count())
    ? before.frameLocator("iframe")
    : before;
  await inner.locator(".site-cta").first().waitFor();
  await page.waitForTimeout(400);
  const [title] = await boxes(inner.locator(".site-hero h2"));
  const [button] = await boxes(inner.locator(".site-cta").first());
  assert.ok(
    title.bottom <= button.y + 1,
    "The headline stands above the button",
  );
  const size = await inner
    .locator(".site-hero h2")
    .first()
    .evaluate((node) => parseFloat(getComputedStyle(node).fontSize));
  assert.ok(size >= 28, `The headline is drawn with ${size} px of 1280`);
});

await browser.close();
if (failed.length) {
  console.error(`${failed.length} checks failed: ${failed.join(", ")}`);
  process.exit(1);
}
console.log(
  "PASS the storefront, its offers and the shop designer look right at every measured width",
);
