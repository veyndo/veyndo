/** The pictures of the operator console, of shop health and of a shop that moves to another installation. */
export default async function take({ base, platform, studio, shop }) {
  const open = (name) => async (page) => {
    await page
      .getByRole("navigation", { name: "Veyndo Platform" })
      .getByRole("button", { name, exact: true })
      .click();
    await page.waitForTimeout(400);
  };
  const dossier = async (page, id = "papierhaus-keller") => {
    await open("Platform")(page);
    await page
      .getByTestId("operations-table")
      .getByRole("button", { name: new RegExp(`${id}$`) })
      .click();
    await page.getByTestId("save-limits").waitFor();
  };
  const moving = (key) => async (page) => {
    await page.goto(
      `${base}/?shop=${key}&studio=commerce&settings=move#merchant`,
    );
    await page.waitForTimeout(500);
  };
  await Promise.all([
    platform("operator-overview", "/#platform"),
    platform("operator-shop-status", "/#platform", open("Platform")),
    platform("operator-performance", "/#platform", open("Performance")),
    platform("operator-capacity", "/#platform", open("Capacity")),
    platform("operator-quality", "/#platform", open("Quality")),
    platform("operator-ai-providers", "/#platform", async (page) => {
      await open("AI providers")(page);
      await page.getByLabel("API endpoint").first().fill("");
      await page.getByRole("heading", { name: "AI providers" }).click();
    }),
    platform("operator-infrastructure", "/#platform", open("Infrastructure")),
    platform("operator-activity", "/#platform", open("Activity")),
    platform("operator-moving-shops", "/#platform", open("Moving shops")),
    platform("operator-shop-lifecycle", "/#platform", (page) =>
      dossier(page, "nord-atelier"),
    ),
    platform("operator-shop-limits", "/#platform", async (page) => {
      await dossier(page);
      await page
        .getByTestId("shop-plans")
        .evaluate((card) =>
          window.scrollTo(
            0,
            card.getBoundingClientRect().top + window.scrollY - 100,
          ),
        );
    }),
    platform("operator-purge-confirmation", "/#platform", async (page) => {
      await dossier(page);
      await page.getByTestId("purge").click();
      const dialog = page.getByRole("dialog");
      await dialog
        .getByRole("textbox")
        .first()
        .fill("Prices of the catalogue mailing were still old in the listing");
      await dialog.getByRole("textbox").last().fill("papierhaus-keller");
    }),
    studio("shop-health", "shopHealth"),
    studio(
      "shop-move-start",
      "commerce",
      (page) =>
        page.getByLabel("Key of the target installation").fill(shop.elsewhere),
      { more: "&settings=move" },
    ),
    studio("shop-move-ready", "commerce", moving("nord-atelier-outlet")),
    studio("shop-move-left-behind", "commerce", moving("nord-atelier-rental")),
  ]);
}
