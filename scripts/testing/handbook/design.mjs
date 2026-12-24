/** The pictures of designing the shop. */
export default async function take({ studio, base, shop }) {
  /** Opens an area in a sandbox of the shop; the introduction to the designer was read before. */
  const staged = (
    name,
    area,
    sandbox,
    steps,
    { more = "", dark = false, ...options } = {},
  ) =>
    studio(
      name,
      "workspace",
      async (page, frame) => {
        await page.evaluate(
          ([key, value, theme]) => {
            sessionStorage.setItem(key, value);
            localStorage.setItem("veyndo.designer.coach.v1", "done");
            localStorage.setItem("rac-studio-theme-v03", theme);
          },
          [
            `veyndo-studio-environment:${shop.id}`,
            sandbox,
            dark ? "dark" : "light",
          ],
        );
        await page.goto(
          `${base}/?shop=${shop.id}&studio=${area}${more}#merchant`,
        );
        await page
          .waitForLoadState("networkidle", { timeout: 4000 })
          .catch(() => {});
        return steps(page, frame);
      },
      options,
    );
  /** Scrolls a part of the screen into view and leaves the frame around it where it is. */
  const scroll = (locator, block) =>
    locator.evaluate((node, block) => {
      node.scrollIntoView({ block });
      document.scrollingElement.scrollTop = 0;
    }, block);
  const top = (locator) => scroll(locator, "start");
  const middle = (locator) => scroll(locator, "center");
  const bottom = (locator) => scroll(locator, "end");
  /** Moves a part of the inspector to its top and the whole designer to the bottom of the screen. */
  const show = async (page, part) => {
    if (part) await top(part);
    await bottom(page.locator(".designer-layout"));
  };
  /** Opens a page of a sandbox in the designer with one of its panels. */
  const designer = (
    name,
    title,
    panel,
    steps = async () => {},
    { sandbox = shop.spring, ...options } = {},
  ) =>
    staged(
      name,
      "design",
      sandbox,
      async (page) => {
        const scenes = page.getByRole("combobox", { name: "Choose a view" });
        await scenes.waitFor();
        if (!(await scenes.innerText()).includes(title))
          await page.getByRole("button", { name: "Next views" }).click();
        await scenes.selectOption({ label: title });
        await page
          .getByRole("button", { name: "Design page", exact: true })
          .click();
        const canvas = page.locator(".designer-layout iframe").contentFrame();
        await canvas.getByRole("heading").first().waitFor();
        if (panel) {
          await page.getByRole("button", { name: "Properties" }).click();
          await page.getByRole("tab", { name: panel }).click();
        }
        await show(page);
        return steps(page, canvas);
      },
      options,
    );
  const opening = "The spring collection is here";

  await Promise.all([
    studio("workspace", "workspace", async (page) =>
      top(page.getByRole("heading", { name: "Your next steps" })),
    ),
    studio("assistant", "assistant"),
    studio(
      "assistant-phone",
      "assistant",
      async (page) =>
        bottom(
          page.locator("form", {
            has: page.getByPlaceholder("Ask about your shop"),
          }),
        ),
      { size: "phone" },
    ),
    studio(
      "assistant-beside-product",
      "productData",
      async (page) => {
        await page.getByRole("button", { name: "Ask Veyndo" }).click();
        await page
          .getByPlaceholder("Ask about your shop")
          .fill(
            "Which care advice is missing in the description of this product?",
          );
      },
      { more: "&entity=bag" },
    ),
    studio("assistant-in-shop-knowledge", "knowledge", async (page) => {
      await page.getByRole("button", { name: "Ask Veyndo" }).click();
      await page
        .getByPlaceholder("Ask about your shop")
        .fill("Which products still need care instructions?");
    }),
    staged("shop-canvas", "design", shop.spring, async (page) => show(page)),
    staged(
      "shop-canvas-phone",
      "design",
      shop.spring,
      async (page) => top(page.locator(".visual-canvas")),
      { size: "phone" },
    ),
    designer("shop-designer-section", "Home", "Edit", async (page, canvas) => {
      await canvas
        .getByRole("heading", { name: "Made slowly, worn for years" })
        .click();
      await show(page);
    }),
    designer("shop-designer-elements", "Home", "Elements"),
    designer(
      "shop-designer-layers",
      "Home",
      "Layers",
      async (page, canvas) => {
        await page.getByRole("button", { name: "Mobile", exact: true }).click();
        await page.getByText("Bestsellers", { exact: true }).click();
        await middle(canvas.getByRole("heading", { name: "Bestsellers" }));
        await show(page);
      },
      { as: "designer", dark: true },
    ),
    designer("shop-designer-agent", "Home", "Agent", async (page, canvas) => {
      await canvas.getByRole("heading", { name: opening }).click();
      await page
        .getByPlaceholder("e.g. Make this headline shorter")
        .fill("Make this headline shorter and lead with the leather tote");
      await page
        .getByRole("combobox", { name: "Options" })
        .selectOption({ label: "3 options side by side" });
      await show(
        page,
        page.getByText("Editing: The spring collection is here"),
      );
    }),
    designer("shop-designer-references", "Home", "Agent", async (page) => {
      await page.getByText("Design alternatives", { exact: true }).click();
      await show(
        page,
        page.getByRole("heading", { name: "Start with a design you like" }),
      );
    }),
    designer("shop-designer-quality", "Home", "Quality"),
    designer("shop-designer-viewports", "Home", "", async (page) => {
      await page.getByRole("button", { name: "Side by side" }).click();
      await show(page);
    }),
    designer("shop-designer-versions", "Home", "History", async (page) => {
      await page.getByText("Page & section history").click();
      const compare = page.getByRole("region", { name: "Compare" });
      await compare
        .getByRole("combobox")
        .first()
        .selectOption({ label: "Winter · 1" });
      await show(page, page.getByRole("heading", { name: "Named versions" }));
    }),
    designer("shop-designer-image", "Home", "Edit", async (page, canvas) => {
      await canvas.getByRole("heading", { name: opening }).click();
      await canvas.getByRole("button", { name: "Image", exact: true }).click();
      await canvas
        .locator("input[type=file]")
        .setInputFiles("frontend/public/media/demo/fashion/blazer.webp");
      await middle(canvas.getByRole("combobox", { name: "Crop" }));
      await show(page);
    }),
    designer(
      "shop-designer-shopper-findings",
      "Spring lookbook",
      "Quality",
      async (page) => {
        await page
          .getByRole("button", { name: "Run simulated shoppers" })
          .click();
        await page.getByRole("status").filter({ hasText: "Checked" }).waitFor();
        await show(
          page,
          page.getByRole("heading", { name: "Shopper findings" }),
        );
      },
    ),
    designer(
      "shop-designer-ab-test",
      "Home",
      "Quality",
      async (page) =>
        show(page, page.getByRole("heading", { name: "A/B test" })),
      { sandbox: shop.tested },
    ),
    designer(
      "shop-designer-columns",
      "Our atelier",
      "Layers",
      async (page, canvas) => {
        await page.getByText("Columns", { exact: true }).click();
        await middle(
          canvas.getByRole("heading", { name: "Made slowly, worn for years" }),
        );
        await show(page);
      },
    ),
    staged(
      "shop-designer-product-data",
      "design",
      shop.spring,
      async (page) => {
        await page
          .getByRole("combobox", { name: "Choose a view" })
          .selectOption({ label: "Product page" });
        await page
          .getByRole("button", { name: "Design product page", exact: true })
          .click();
        await page.getByRole("button", { name: "Edit product data" }).click();
        await page
          .getByRole("textbox", { name: "Short description" })
          .waitFor();
        await show(page);
      },
    ),
    staged("app-canvas", "developers", shop.spring, async () => {}, {
      more: `&build=${shop.build}`,
    }),
    staged(
      "selective-release",
      "productData",
      shop.texts,
      async (page, frame) => {
        await frame();
        await page.goto(
          `${base}/?shop=${shop.id}&studio=environments#merchant`,
        );
        await page.getByRole("checkbox", { name: "Harbor Wool Coat" }).check();
        await top(page.getByRole("button", { name: "Select all" }));
        await frame();
        await page.getByRole("button", { name: /^Publish.* · 1$/ }).click();
        await page.getByRole("button", { name: "Contents" }).first().click();
        const contents = page.getByRole("region", { name: /^Contents/ });
        await contents.getByText("New and changed").waitFor();
        await bottom(contents);
        await frame();
      },
      { more: "&entity=coat" },
    ),
  ]);
}
