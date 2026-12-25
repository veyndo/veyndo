/** The pictures of the settings, channels, campaigns, flows, the Email app and the first setup. */
const button = (page, name) =>
  page.locator("main").getByRole("button", { name, exact: true });
const heading = (page, name) =>
  page.getByRole("heading", { name, exact: true }).first();

/** Brings the part a picture is about to the upper edge, `room` pixels below the top bar. */
const upTo = (locator, room = 24) =>
  locator.evaluate((element, margin) => {
    element.style.scrollMarginTop = `${margin}px`;
    element.scrollIntoView({ block: "start", behavior: "instant" });
  }, room);

/** Chooses an entry of a list and takes the pointer away, so that no row looks hovered. */
async function choose(page, title) {
  await page.getByRole("button", { name: new RegExp(`^${title}`) }).click();
  await page.mouse.move(0, 0);
}

/** Opens one kind of definition and in it the one with this title. */
async function definition(page, kind, title) {
  await button(page, kind).click();
  await choose(page, title);
  await page
    .getByRole("textbox", { name: "Title" })
    .and(page.locator(`[value="${title}"]`))
    .waitFor();
}

/** The language picker of a definition stays above its scrolled form. */
const PICKER = 116;

/** The three steps of the channel guide with the state each one reaches; nothing is created. */
async function newChannel(page, frame) {
  await button(page, "+ Create sales channel").click();
  await page
    .getByRole("textbox", { name: "Channel name" })
    .fill("Atelier Outlet");
  await frame();
  await button(page, "Next").click();
  await button(page, "German (Germany)").click();
  await button(page, "Dutch (Netherlands)").click();
  await frame();
  await button(page, "Next").click();
  await button(page, "Create sales channel").waitFor();
  await frame();
}

/** A one-step flow gets a branch and an action behind it; the draft is not saved. */
async function branch(page, frame) {
  await definition(page, "Event flows", "Order received");
  await page
    .getByRole("combobox", { name: "Perform this action" })
    .selectOption({ label: "Flow canvas" });
  const canvas = async () => {
    await upTo(heading(page, "Flow canvas"), PICKER);
    await frame();
  };
  const card = (title) =>
    page.getByRole("article").filter({ hasText: title }).getByRole("combobox");
  await canvas();
  await button(page, "+ Add branch").click();
  await card("02 · Condition").first().selectOption({ label: "Saved rule" });
  await card("02 · Condition")
    .nth(1)
    .selectOption({ label: "Order of a partner boutique" });
  await canvas();
  await button(page, "+ Add action").click();
  await card("03 · Action").first().selectOption({ label: "Tag order" });
  await page.getByRole("textbox", { name: "Tags" }).fill("wholesale");
  await canvas();
}

export default async function take({ studio }) {
  const settings = (name, area, steps = async () => {}, options = {}) =>
    studio(
      name,
      "commerce",
      async (page) => {
        await page
          .getByRole("navigation", { name: "Settings" })
          .locator('[aria-current="page"]')
          .evaluate((entry) => entry.scrollIntoViewIfNeeded());
        await steps(page);
      },
      { more: `&settings=${area}`, ...options },
    );
  const channels = (name, steps) => studio(name, "channels", steps);
  const automation = (name, steps) => studio(name, "automation", steps);
  const email = (name, steps) =>
    studio(name, "apps", steps, { more: "&app=email" });
  const setup = (name, options) =>
    studio(
      name,
      "setup",
      async (page) => {
        await page.getByText("3 shipping and 3 payment methods").waitFor();
        await page.evaluate(() => document.activeElement.blur());
        await upTo(heading(page, "Set up your business"));
      },
      { as: "starter", ...options },
    );

  await Promise.all([
    settings("company-details", "masterData", (page) =>
      upTo(page.getByRole("group", { name: "Company & legal identity" }), 0),
    ),
    settings("legal-and-privacy", "legal", (page) =>
      upTo(button(page, "Requirements"), 16),
    ),
    settings("content-languages", "languages", (page) =>
      upTo(heading(page, "Languages")),
    ),
    settings("delivery-countries", "countries", (page) =>
      upTo(page.getByText("World catalogue", { exact: true }), 80),
    ),
    settings("shop-currencies", "currencies", (page) =>
      upTo(heading(page, "Currencies offered")),
    ),
    studio("settings-phone", "commerce", undefined, {
      size: "phone",
      more: "&settings=currencies",
    }),
    settings("tax-destination-rules", "taxes", (page) =>
      upTo(heading(page, "Standard tax"), 8),
    ),
    settings("shipping-methods", "shipping", async (page) => {
      await choose(page, "Standard delivery");
      await upTo(heading(page, "Standard delivery"));
    }),
    settings("payment-methods", "payment", async (page) => {
      await choose(page, "Invoice");
      await upTo(heading(page, "Payment methods"));
    }),
    settings("customer-groups", "customerGroups", async (page) => {
      await choose(page, "Partner boutiques");
      await upTo(heading(page, "Customer groups"));
    }),
    settings("company-purchasing-settings", "b2b", (page) =>
      upTo(heading(page, "Company purchasing")),
    ),
    channels("sales-channels"),
    channels("channel-wizard-type", async (page) => {
      await button(page, "+ Create sales channel").click();
    }),
    channels("channel-wizard", newChannel),
    channels("channel-currencies", async (page) => {
      await page
        .getByRole("article")
        .filter({ hasText: "Nord Atelier Benelux" })
        .getByRole("button")
        .click();
      await button(page, "Inherited settings").click();
      await button(page, "Currencies").click();
      await heading(page, "Currencies offered").waitFor();
      await upTo(button(page, "Currencies"));
    }),
    automation("rule-editor", async (page) => {
      await definition(page, "Rules", "Free gift wrap");
      await upTo(
        page.getByRole("combobox").filter({ hasText: "AND group" }).first(),
        PICKER + 8,
      );
    }),
    automation("campaign-editor", async (page) => {
      await definition(page, "Coupons & campaigns", "Winter weeks");
      await upTo(page.getByRole("checkbox", { name: "Enabled" }), PICKER);
    }),
    automation("flow-canvas", async (page) => {
      await definition(page, "Event flows", "Care after the order");
      await upTo(heading(page, "Flow canvas"), PICKER);
    }),
    automation("flow-branch-added", branch),
    studio("team-and-roles", "users", (page) =>
      upTo(heading(page, "Team members")),
    ),
    email("email-delivery-app", (page) =>
      upTo(heading(page, "Email delivery"), 60),
    ),
    email("email-invoice-details-template", async (page) => {
      await page
        .getByRole("combobox", { name: "Message type" })
        .selectOption({ label: "Invoice payment details" });
      await upTo(heading(page, "Message templates"));
    }),
    studio("shop-setup-welcome", "setup"),
    setup("shop-setup-products"),
    setup("shop-setup-phone", { size: "phone" }),
  ]);
}
