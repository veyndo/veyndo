/** The pictures of selling: storefront, checkout, orders, customers, register, buying companies, reports, visitors and suppliers. */

const PHONE = { size: "phone" };
const button = (area, name) => area.getByRole("button", { name });

/** Scrolls an element to the upper edge, `room` pixels below the header that stays in place. */
const below = (locator, room = 48) =>
  locator.evaluate((element, margin) => {
    element.style.scrollMarginTop = `${margin}px`;
    element.scrollIntoView({ behavior: "instant" });
  }, room);

/** Waits for the shop's name; a storefront that got no answer shows its ID until it is loaded again. */
async function named(page) {
  const name = page.getByRole("link", { name: /^Nord Atelier GmbH/ });
  if (!(await name.isVisible())) await page.reload();
  await name.waitFor();
}

/** Puts the product on the screen into the cart and waits for the checkout. */
async function checkout(page) {
  await button(page, "Add to cart").click();
  const dialog = page.getByRole("dialog", { name: "Checkout" });
  await dialog.getByRole("textbox", { name: "Email" }).waitFor();
  return dialog;
}

/** The checkout with the details of a buyer without an account. */
async function guest(page) {
  const dialog = await checkout(page);
  for (const [label, value] of [
    ["Email", "clara.winter@example.test"],
    ["First name", "Clara"],
    ["Last name", "Winter"],
    ["Street and house number", "Lindenallee 4"],
    ["Postal code", "00104"],
    ["City", "Musterhausen"],
  ])
    await dialog.getByRole("textbox", { name: label }).fill(value);
  return dialog;
}

async function review(dialog) {
  await button(dialog, "Review order").click();
  await button(dialog, /^Order with/).waitFor();
}

async function complete(page, dialog) {
  await button(dialog, /^Order with/).click();
  await page.getByText("A little something to look forward to.").waitFor();
}

/** An order the shop writes for Clara Winter, up to the review before it is placed. */
async function writtenOrder(page) {
  await button(page, "Create order").click();
  await page.getByRole("option", { name: /Clara Winter/ }).click();
  await page.getByRole("heading", { name: "Shipping address" }).waitFor();
  for (const product of ["Harbor Wool Coat", "Soft Wool Scarf"]) {
    await page.getByLabel("Search products or SKU").fill(product);
    await button(page, new RegExp(product)).first().click();
  }
  await button(page, "Review order").click();
  const heading = page.getByRole("heading", { name: "Ready for your review" });
  await heading.waitFor();
  await below(heading);
}

/** The order itself; the steps still owed stand above it. */
const order = (page) => below(button(page, /Back$/));

async function newCompany(page) {
  await button(page, "New company").click();
  const dialog = page.getByRole("dialog");
  await dialog
    .getByRole("textbox", { name: "Name", exact: true })
    .fill("Haddad Studio");
  await dialog.getByRole("option", { name: /Amira Haddad/ }).waitFor();
}

/** The same dialog with its customer chosen, short enough for a phone. */
async function newCompanyFor(page) {
  await newCompany(page);
  await page.getByRole("option", { name: /Amira Haddad/ }).click();
  await button(page, "Choose another customer").waitFor();
}

/** The register without the navigation of the Studio, with a bag in the current sale. */
async function sale(page) {
  await button(page, "Open register mode").click();
  await button(page, "Add product: Everyday Leather Tote").click();
  await page.getByText("Added to the sale: Everyday Leather Tote").waitFor();
}

const tender = (page) => page.getByLabel("Cash received").fill("200.00");

export default async function take({ studio, storefront, shop, base }) {
  const customer = { more: `&entity=${shop.customer}` };
  await Promise.all([
    storefront("storefront", "/", named),
    storefront("product-sizes", "/products/coat", async (page, frame) => {
      await named(page);
      await frame();
      const large = { name: "L", exact: true };
      await page.getByRole("button", large).click();
      await page.getByRole("button", { ...large, pressed: true }).waitFor();
      await frame();
      await checkout(page);
      await frame();
    }),
    storefront("checkout-details", "/products/coat", async (page) => {
      await named(page);
      await guest(page);
    }),
    studio("orders", "orders"),
    studio("order-detail", "orders", order, { more: `&entity=${shop.order}` }),
    studio("customers", "customers"),
    studio("customer-detail", "customers", undefined, customer),
    studio("customer-detail-phone", "customers", undefined, {
      ...PHONE,
      ...customer,
    }),
    studio("order-for-customer", "orders", writtenOrder),
    studio("order-for-customer-phone", "orders", writtenOrder, PHONE),
    studio("company-new", "b2b", newCompany),
    studio("company-new-phone", "b2b", newCompanyFor, PHONE),
    studio("merchant-reports", "overview"),
    studio("visitor-insights", "knowledge", async (page) => {
      await button(page, "Visitor insights").click();
      await page.getByRole("heading", { name: "Shopping steps" }).waitFor();
    }),
    studio("supplier-links", "channels", async (page) => {
      await button(page, /AI channels/)
        .first()
        .click();
      return page.getByRole("article").filter({
        has: page.getByRole("heading", { name: /Reorder in the Veyndo/ }),
      });
    }),
    studio(
      "customer-simulator",
      "knowledge",
      async (page) => {
        await page
          .getByRole("banner")
          .getByRole("combobox")
          .first()
          .selectOption({ label: "Spring collection" });
        await button(page, "Test customers from my catalogue").click();
        await button(page, "Use these suggestions").waitFor();
      },
      { more: "&knowledgeSection=scenarios" },
    ),
    studio("register", "pos", async (page) => {
      await sale(page);
      await tender(page);
    }),
    studio("register-variants", "pos", async (page) => {
      await button(page, "Open register mode").click();
      await button(page, "Add product: Harbor Wool Coat").click();
      await page.getByRole("dialog", { name: "Choose variant" }).waitFor();
    }),
    studio("register-order", "orders", order, {
      more: `&entity=${shop.registerSale}`,
    }),
  ]);
  // These sell something, so they come after the lists.
  await Promise.all([
    storefront("checkout-steps", "/products/coat", async (page, frame) => {
      await named(page);
      const dialog = await guest(page);
      await frame();
      await review(dialog);
      await frame();
      await complete(page, dialog);
      await frame();
    }),
    storefront("checkout-complete", "/products/dress", async (page) => {
      await named(page);
      const dialog = await guest(page);
      await review(dialog);
      await complete(page, dialog);
    }),
    storefront(
      "checkout-phone-francs",
      "/",
      async (page) => {
        await page.goto(`${base}/products/bag?shop=${shop.supplier}`);
        await button(page, "Reject optional").click();
        await button(page, "Menu").click();
        await page.getByLabel("Currency").selectOption("CHF");
        await button(page, "Close menu").click();
        await page.getByRole("main").getByText(/^CHF/).first().waitFor();
        const dialog = await guest(page);
        await review(dialog);
        await below(dialog.getByRole("heading", { name: "Your order" }), 16);
      },
      PHONE,
    ),
    studio(
      "register-phone",
      "pos",
      async (page) => {
        await sale(page);
        await button(page, /^Current sale/).click();
        await tender(page);
        await button(page, "Complete sale").scrollIntoViewIfNeeded();
      },
      PHONE,
    ),
    studio("register-sale-recorded", "pos", async (page) => {
      await sale(page);
      await tender(page);
      await button(page, "Complete sale").click();
      await button(page, "Create receipt").click();
      await button(page, /Open PDF receipt/).waitFor();
    }),
  ]);
}
