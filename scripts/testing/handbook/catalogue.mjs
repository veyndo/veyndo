/** The pictures of the catalogue: products, variants, media, categories, imports and the lists they are found in. */
const DELIVERY = `name,price,description,productNumber,imageUrl
"Wool care brush",24.00,"Beech wood with natural bristles, lifts lint without pulling the fibres.",CARE-01,
"Cedar hanger set",32.00,"Three hangers of cedar wood, wide at the shoulder.",CARE-02,
"Cashmere comb",18.50,"Removes pilling from fine knitwear.",CARE-03,
"Travel garment bag",45.00,"Cotton cover with a long zip, folds to the size of a book.",CARE-04,
`;

export default async function take({ studio, storefront, shop }) {
  const section = (name, title, steps = async () => {}, product = "coat") =>
    studio(
      name,
      "productData",
      async (page, frame) => {
        await page.getByRole("tab", { name: title, exact: true }).click();
        return steps(page, frame);
      },
      { more: `&entity=${product}` },
    );
  const catalogue = (name, tab, steps) =>
    studio(name, "productData", async (page) => {
      await page.getByRole("tab", { name: tab }).click();
      return steps(page);
    });
  await Promise.all([
    studio("products", "productData"),
    catalogue("catalogue-preparation", "Prepare catalogue", async (page) => {
      await page.getByText("Merino Beanie").waitFor();
      await top(page.getByRole("tablist"));
    }),
    section("product-general", "General"),
    section("product-pricing", "Prices & stock"),
    section("product-media", "Media"),
    section("product-variants", "Variants"),
    section("product-assignments", "Categories & channels"),
    section("product-specifications", "Specifications"),
    section("product-seo", "SEO"),
    section("product-cross-selling", "Cross-selling"),
    section("product-downloads", "Attachments & downloads"),
    section("product-reviews", "Reviews"),
    section("product-languages", "General", languages),
    section("product-history", "General", takeBack, "scarf"),
    section("product-model-studio", "Media", preview, shop.stool.oak),
    studio("product-editor-phone", "productData", async () => {}, {
      more: "&entity=coat",
      size: "phone",
    }),
    studio("grid-columns", "orders", columns),
    studio("grid-question", "orders", question),
    studio("grid-orders-phone", "orders", scrolled, { size: "phone" }),
    studio("grid-columns-phone", "orders", columns, { size: "phone" }),
    studio("grid-orders-dark", "orders", dark, { as: "evening" }),
    studio("import-centre", "imports", rejected),
    studio("catalogue-source", "assistant", chosen),
    studio("catalogue-source-phone", "assistant", chosen, { size: "phone" }),
    studio("catalogue-review", "assistant", reviewed),
    studio("catalogue-private-product", "productData", (page) =>
      inside(page, shop.sandbox),
    ),
    storefront("collection", "/", (page) =>
      top(page.locator("#collection"), 100),
    ),
    storefront("product-recommendations", "/products/coat", (page) =>
      top(page.getByRole("region", { name: "Chosen to go together" })),
    ),
    storefront("product-model-storefront", `/products/${shop.stool.oak}`, turn),
  ]);
  await catalogue("category-tree", "Categories", moveCategory);
}

const away = (page) => page.mouse.move(0, 0);

/** Scrolls an element to the top of what is visible, `space` pixels below the edge, and takes the pointer away. */
async function top(element, space = 24) {
  await element.evaluate((node, margin) => {
    node.style.scrollMarginTop = `${margin}px`;
    node.scrollIntoView();
  }, space);
  await away(element.page());
}

async function languages(page, frame) {
  const picker = page.getByLabel("Content language");
  for (const [language, name] of [
    ["en", "Harbor Wool Coat"],
    ["de", "Harbor Wollmantel"],
    ["fr", "Manteau en laine Harbor"],
  ]) {
    await picker.selectOption(language);
    await page.getByRole("heading", { name, level: 1 }).waitFor();
    await frame();
  }
}

/** Finds the version that spoiled a description, restores the one before it and shows the product again. */
async function takeBack(page, frame) {
  await frame();
  await page.getByRole("button", { name: /Version history/ }).click();
  await page
    .getByRole("button", { name: /View changes/ })
    .first()
    .click();
  const restore = page.getByRole("button", { name: "Restore previous state" });
  await restore.scrollIntoViewIfNeeded();
  await frame();
  await restore.click();
  const dialog = page.getByRole("dialog");
  await dialog.waitFor();
  await frame();
  await dialog.getByRole("button", { name: "Restore version" }).click();
  await page.getByText("long enough to wrap twice").first().waitFor();
  await frame();
}

async function preview(page) {
  const models = page.getByRole("region", { name: "3D models" });
  await models.getByRole("button", { name: /View in 3D/ }).click();
  await models.getByText("Drag to rotate").waitFor();
  await top(models, 95);
}

async function turn(page) {
  await page.getByRole("button", { name: /View in 3D/ }).click();
  await page.getByText("Drag to rotate").waitFor();
  await page.getByRole("button", { name: "Ocean" }).click();
  await page.getByText("SKU NA-9100-B").waitFor();
  await page.getByText("Drag to rotate").waitFor();
}

const columns = (page) => page.getByText("Columns", { exact: true }).click();

const scrolled = (page) => top(page.getByPlaceholder("Search this list"));

async function question(page) {
  await page.getByRole("button", { name: "Ask your list" }).click();
  await page
    .getByLabel("Describe what you want to find")
    .fill("Show all orders from Clara Winter");
}

async function dark(page) {
  await page.getByRole("button", { name: /theme/i }).click();
  await away(page);
}

async function rejected(page) {
  await page.getByRole("button", { name: "spring-accessories.ndjson" }).click();
  await page.getByTestId("import-errors").waitFor();
}

async function chosen(page) {
  await page.getByRole("button", { name: "Product or shop URL" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Upload CSV" }).click();
  await dialog
    .getByLabel("Private sandbox")
    .selectOption({ label: "Spring collection" });
  await dialog.locator("input[type=file]").setInputFiles({
    name: "wool-care-delivery.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(DELIVERY),
  });
  await dialog.getByText("wool-care-delivery.csv").waitFor();
}

async function reviewed(page) {
  await chosen(page);
  await page.getByRole("button", { name: "Prepare product preview" }).click();
  await page.getByLabel("Reviewed tax rate").fill("19");
}

async function inside(page, sandbox) {
  await page.locator(".environment-switch").selectOption(sandbox);
  await page.getByText("Wool care brush").click();
  await page.getByRole("heading", { name: "Wool care brush" }).waitFor();
  await away(page);
}

/** Drags a category from one parent into another and opens it. */
async function moveCategory(page) {
  const tree = page.getByRole("tree");
  const row = (name) => tree.getByRole("treeitem", { name });
  const expand = (name) =>
    row(name).getByRole("button", { name: "Show subcategories" }).click();
  await expand("Catalog");
  await expand("Home");
  await row("Small gifts").dragTo(row("Accessories"));
  await page.getByText("Category moved.").waitFor();
  await row("Small gifts")
    .getByRole("button", { name: /Small gifts/ })
    .click();
  await page.getByRole("heading", { name: "Small gifts" }).waitFor();
  await top(page.getByRole("tablist"));
}
