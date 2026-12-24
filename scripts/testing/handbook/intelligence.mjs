/** The pictures of knowledge, price boundaries, goals and experiments, private twins and agent commerce. */
const COAT = "Harbor Wool Coat";
const CARE =
  "Wear the scarf in turns so that the wool can rest for a day. Wash it by hand in cold water with a wool detergent and dry it flat on a towel. Comb the fringe while it is still damp.";

export default async function take({ shop, studio }) {
  /** A part of Shop intelligence in the live shop. */
  const intelligence = (name, section, steps) =>
    studio(name, "knowledge", async (page, frame) => {
      await page.getByRole("button", { name: section, exact: true }).click();
      return steps?.(page, frame);
    });
  /** The customer simulator inside one of the private copies. */
  const twin = (name, copy, steps) =>
    studio(
      name,
      "knowledge",
      async (page) => {
        await page
          .getByRole("combobox")
          .filter({ hasText: "Live shop" })
          .selectOption({ label: copy });
        await page.getByText(`Shop twin · ${copy}`).waitFor();
        return steps?.(page);
      },
      { more: "&knowledgeSection=scenarios" },
    );

  await Promise.all([
    // The guide of the sequence is public for a moment, so the overview counts first.
    intelligence("knowledge-overview", "Overview").then(() =>
      intelligence("knowledge-publication", "Sources", publish),
    ),
    intelligence("knowledge-connections", "Connections", async (page) => {
      await page.getByRole("button", { name: COAT }).first().click();
      await page.getByRole("heading", { name: COAT }).waitFor();
    }),
    intelligence("knowledge-source-editor", "Sources", async (page) => {
      await page.getByRole("button", { name: "Add knowledge" }).click();
      await page.getByLabel("Title").fill("Caring for the Soft Wool Scarf");
      await page.getByLabel("Knowledge type").first().selectOption("care");
      await page.getByLabel("Source text").fill(CARE);
      await page.getByLabel("Find product").fill("Soft Wool Scarf");
      await page.getByRole("button", { name: "Find product" }).click();
      const scope = page.getByLabel("Applies to");
      await scope.selectOption({ label: "Soft Wool Scarf" });
      await top(page.getByRole("heading", { name: "New knowledge source" }));
    }),
    intelligence("knowledge-evidence", "Test & use", async (page) => {
      await page.getByLabel("Products").selectOption({ label: COAT });
      const question = page.getByLabel("Question to test");
      await question.fill("Can I wash the coat or put it in the dryer?");
      await page
        .getByRole("button", { name: "Inspect available evidence" })
        .click();
      await page.getByRole("heading", { name: "Sources" }).waitFor();
      await top(question);
    }),
    intelligence("price-autopilot", "AI boundaries", async (page) => {
      await page.getByText("Today (UTC)").waitFor();
      await top(
        page.getByRole("heading", { name: "Control AI price changes" }),
      );
    }),
    intelligence("price-boundaries", "AI boundaries", async (page) => {
      await page.getByText("Today (UTC)").waitFor();
      await top(page.getByText("Who approves price changes?"));
    }),
    intelligence("goals", "Experiments", async (page) => {
      const goals = page.getByRole("region", { name: "Goals" });
      await goals.getByText("New goal").click();
      await goals.getByLabel("What is measured").selectOption("paidOrders");
      await goals.getByLabel("Refund rate, at most (%)").fill("10");
      await goals.getByLabel("Budget at stake").fill("300");
      await goals.getByLabel("Deadline").fill("2027-03-31");
      await goals
        .getByLabel("The goal in your words")
        .fill("More paid orders before spring, with few returns");
      await top(goals);
    }),
    intelligence("experiment-result", "Experiments", async (page) => {
      const card = page.locator("article.knowledge-source-card").first();
      await card.getByRole("button", { name: "Read current result" }).click();
      await card.getByText("Improved").waitFor();
      return card;
    }),
    twin("shop-twin-ready", "Copy of the shop"),
    twin("shop-twin-no-stock", "Copy without stock"),
    twin("shop-twin-import", "Winter accessories"),
    twin("attack-test", "Copy of the shop", async (page) => {
      await page.getByText("Send the same order twice").waitFor();
      await top(page.getByRole("heading", { name: "Attack test" }).last());
    }),
    studio("attack-test-release", "environments", async (page) => {
      const copy = page.getByRole("combobox", { name: "Private sandbox" });
      await copy.selectOption({ label: "Winter accessories" });
      await page.getByText("9 of 9 attacks were refused.").waitFor();
      await top(copy);
    }),
    studio("agent-commerce", "agents"),
    hosted("signed-offers", "channels", async (page) => {
      await page.getByRole("button", { name: /AI channels/ }).click();
    }),
    hosted("sovereign-ai", "knowledge", async (page) => {
      await page.getByRole("button", { name: "AI boundaries" }).click();
    }),
  ]);

  /** The same shop in the process whose operator gives every shop a domain and admits only models of his own. */
  function hosted(name, area, steps) {
    return studio(name, area, async (page) => {
      await page.goto(
        `${shop.hosted}/?shop=${shop.id}&studio=${area}#merchant`,
      );
      await page.getByRole("button", { name: "Sign out" }).waitFor();
      return steps(page);
    });
  }

  /** A private guide becomes public, frame by frame, and private again for the next run. */
  async function publish(page, frame) {
    const decide = async (name) => {
      await page.getByRole("button", { name, exact: true }).click();
      if (name.startsWith("Publish")) await frame();
      await page.getByRole("button", { name: "Confirm decision" }).click();
      await page.getByRole("dialog").waitFor({ state: "detached" });
    };
    await page.getByRole("button", { name: shop.care }).click();
    await top(page.getByRole("heading", { name: shop.care }));
    await frame();
    await decide("Publish for customers");
    await top(page.getByText("Decision saved."));
    await frame();
    await decide("Make private");
  }
}

/** Brings an element to the upper edge of the screen, below the header bar, and takes the mouse away from it. */
async function top(target) {
  await target.first().evaluate((element) => {
    element.style.scrollMarginTop = "56px";
    element.scrollIntoView({ block: "start" });
  });
  await target.page().mouse.move(0, 0);
}
