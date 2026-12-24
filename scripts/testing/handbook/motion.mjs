/** The pictures of pages with motion: their editor in the shop designer and what a shopper sees. */
export default async function take({ studio, storefront, shop }) {
  /** Scrolls a pane of the designer until an element is this far below its upper edge; the frame around it stays where it is. */
  const show = async (pane, element, gap) => {
    const [edge, box] = [await pane.boundingBox(), await element.boundingBox()];
    await pane.evaluate(
      (node, by) => node.scrollBy({ top: by, behavior: "instant" }),
      box.y - edge.y - gap,
    );
  };
  /** One page of the sandbox in the designer, with the panel of a mode beside it. */
  const designer = (name, title, mode, steps) =>
    studio(name, "design", async (page) => {
      await page.evaluate(() =>
        localStorage.setItem("veyndo.designer.coach.v1", "done"),
      );
      await page
        .getByRole("combobox", { name: "Staging & releases" })
        .selectOption(shop.sandbox);
      const pages = page.getByRole("button", { name: "Pages & sections" });
      await pages.click();
      await page
        .getByRole("navigation", { name: "Pages" })
        .getByRole("button", { name: title })
        .click();
      await pages.click();
      const canvas = page.frameLocator(".designer-canvas iframe");
      await canvas.locator(".site-section").first().waitFor();
      const modes = page.getByRole("tablist").first();
      if (!(await modes.isVisible()))
        await page.getByRole("button", { name: "Properties" }).click();
      await page.getByRole("tab", { name: mode }).click();
      await page
        .locator(".studio-content")
        .evaluate((node) => (node.scrollTop = node.scrollHeight));
      await page.mouse.move(0, 0);
      await steps({
        page,
        canvas,
        panel: page.locator(".designer-panel-scroll"),
      });
    });
  const heroEditor = async ({ canvas, panel }) => {
    await canvas.locator(".cine-hero").click();
    await show(
      panel,
      panel.getByRole("heading", { name: "Cinematic hero" }),
      16,
    );
  };
  /** A published page with the motion of a shopper who does not ask for less of it. */
  const visit = (name, slug, steps = async () => {}) =>
    storefront(name, `/#page/${slug}`, async (page, frame) => {
      await page.locator(".site-section").first().waitFor();
      const choice = page.getByRole("button", { name: "Reject optional" });
      if (await choice.isVisible())
        await choice.click({ timeout: 2000 }).catch(() => {});
      await choice.waitFor({ state: "hidden" });
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.waitForFunction(
        () => matchMedia("(prefers-reduced-motion: no-preference)").matches,
      );
      await page.evaluate(() => dispatchEvent(new Event("scroll")));
      return steps(page, frame);
    });
  /** Scrolls until the middle of an element is at a share of the window's height; pictures that load on the way may move it once more. */
  const stand = async (page, element, share = 0.5) => {
    for (let step = 0; step < 3; step += 1) {
      await element.evaluate((node, at) => {
        const box = node.getBoundingClientRect();
        scrollBy({
          top: box.top + box.height / 2 - innerHeight * at,
          behavior: "instant",
        });
      }, share);
      await page.waitForTimeout(300);
    }
  };
  await Promise.all([
    designer("cinematic-experiences", "Home", "Elements", ({ panel }) =>
      show(panel, panel.locator(".is-experience").first(), 2),
    ),
    designer(
      "cinematic-elements",
      "Seasonal campaign",
      "Elements",
      ({ panel }) =>
        show(
          panel,
          panel.getByRole("heading", { name: "Cinematic elements" }),
          16,
        ),
    ),
    designer("cinematic-element-editor", "Product launch", "Edit", heroEditor),
    designer(
      "cinematic-timeline",
      "Seasonal campaign",
      "Edit",
      async ({ canvas, panel }) => {
        await canvas.locator(".cine-hero").click();
        await panel.getByLabel(/Preview at/).fill("25");
        await show(
          panel,
          panel.getByRole("group", { name: "Scene and timeline" }),
          16,
        );
      },
    ),
    designer(
      "cinematic-quality-checks",
      "Seasonal campaign",
      "Quality",
      async ({ page, canvas, panel }) => {
        await panel
          .getByRole("listitem")
          .filter({ hasText: "quote" })
          .getByRole("button", { name: "Show" })
          .click();
        await page.waitForTimeout(400);
        await show(
          page.locator(".designer-canvas"),
          canvas.locator(".cine-quote"),
          260,
        );
      },
    ),
    designer(
      "cinematic-agent-request",
      "Home",
      "Agent",
      async ({ canvas, panel }) => {
        await canvas.locator(".site-section").first().click();
        await panel
          .getByLabel("Your instruction")
          .fill("Make this more cinematic");
        await show(panel, panel.getByRole("button", { name: "Send" }), 520);
      },
    ),
    visit("cinematic-launch-scroll", "launch", async (page, frame) => {
      await frame();
      const stops = [
        [page.locator(".cine-reveal"), 0.72],
        [page.getByRole("heading", { name: "The idea" }), 0.5],
        [page.getByRole("heading", { name: "The making" }), 0.5],
        [page.getByRole("heading", { name: "Yours" }), 0.5],
        [page.locator(".cine-spotlight"), 0.5],
        [page.locator(".cine-countdown"), 0.5],
      ];
      for (const [element, share] of stops) {
        await stand(page, element, share);
        await frame();
      }
    }),
    visit("cinematic-launch-page", "launch"),
    visit("cinematic-launch-story", "launch", (page) =>
      stand(page, page.getByRole("heading", { name: "The making" }), 0.7),
    ),
    visit("cinematic-lookbook", "lookbook", async (page) => {
      await stand(page, page.locator(".cine-lookbook"));
      await page
        .getByRole("button", { name: "Show Everyday Leather Tote" })
        .click();
    }),
    visit("cinematic-seasonal-campaign", "season"),
    visit("cinematic-brand-story", "brand"),
  ]);
  // The browser remembers the appearance for every tab of the member, so the dark picture comes last.
  await designer(
    "cinematic-element-editor-dark",
    "Product launch",
    "Edit",
    async (screen) => {
      await screen.page.getByRole("button", { name: "Switch theme" }).click();
      await heroEditor(screen);
    },
  );
}
