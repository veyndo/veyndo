/** The merchant's way from a goal to its result in Chromium; scripts/cognitive_experiments.py owns the server, the shop and what visitors do between the steps. */
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const step = process.argv[2];
const given = JSON.parse(process.env.EXPERIMENT_JOURNEY);
assert.match(
  given.base,
  /^http:\/\/127\.0\.0\.1:\d+$/,
  "The journey runs on loopback",
);
const TITLE = "More revenue per visitor without more returns";
const browser = await chromium.launch();
const context = await browser.newContext({
  locale: "en-GB",
  viewport: { width: 1360, height: 960 },
  ...(existsSync(given.state) && { storageState: given.state }),
});
const page = await context.newPage();
page.setDefaultTimeout(30000);
const failures = [];
page.on("pageerror", (error) => failures.push(error.message));

/** Opens the experiments of the shop, signed in once per journey. */
async function experiments() {
  await page.goto(
    `${given.base}/?shop=${given.shop}&studio=knowledge#merchant`,
  );
  if (!existsSync(given.state)) {
    await page.getByRole("combobox").last().selectOption({ label: "English" });
    await page.getByRole("textbox", { name: /^E-?mail/i }).fill(given.email);
    await page.getByRole("textbox", { name: /^Password/ }).fill(given.password);
    await page
      .getByRole("button", { name: "Sign in", exact: true })
      .last()
      .click();
    await page.getByRole("button", { name: "Sign out" }).waitFor();
    await context.storageState({ path: given.state });
    await page.goto(
      `${given.base}/?shop=${given.shop}&studio=knowledge#merchant`,
    );
  }
  await page.getByRole("button", { name: "Experiments", exact: true }).click();
  await page.getByRole("region", { name: "Goals" }).waitFor();
}

/** The card of the one experiment of the shop. */
const card = () => page.locator("article.knowledge-source-card");
const shown = (text) => card().getByText(text).first().waitFor();

const steps = {
  /** States the goal, takes the suggestion for it, registers the experiment and starts it. */
  async goal() {
    const goals = page.getByRole("region", { name: "Goals" });
    await goals.getByText("New goal").click();
    await goals.getByLabel("The goal in your words").fill(TITLE);
    await goals.getByLabel("Refund rate, at most (%)").fill("20");
    await goals.getByLabel("Budget at stake").fill("200");
    await goals.getByLabel("Deadline").fill(given.deadline);
    await goals
      .getByRole("button", { name: "Approve goal and budget" })
      .click();
    await goals.getByRole("article").getByText(TITLE).waitFor();
    await goals
      .getByText("€0.00 of €200.00 reserved, €100.00 per step")
      .waitFor();

    await goals.screenshot({ path: path.join(given.screens, "goal.png") });

    await page.getByLabel("For the goal").selectOption({ label: TITLE });
    await page
      .getByRole("button", { name: "Suggest from shop figures" })
      .click();
    await page.getByText("The suggestion answers this:").waitFor();
    const answered = page.locator(".experiment-suggestion p", {
      hasText: "The suggestion answers this:",
    });
    assert.match(
      await answered.innerText(),
      /Last 30 days: 230 of 230 visitors looked at a product and put nothing in the cart\./,
    );
    await page
      .getByText("The form below is prefilled. Check it, then register.")
      .waitFor();
    assert.equal(
      await page.getByLabel("Fixed duration (hours)").inputValue(),
      "720",
    );
    assert.equal(
      await page.getByLabel("Minimum cart units per arm").inputValue(),
      "100",
    );
    await page.getByRole("button", { name: "Register experiment" }).click();
    await card()
      .getByRole("button", { name: "Start randomized assignment" })
      .click();
    await card()
      .getByRole("button", { name: "Stop early; invalidate causal result" })
      .waitFor();
    await goals
      .getByText("€100.00 of €200.00 reserved, €100.00 per step")
      .waitFor();
  },
  /** Reads the one result with its sample, its interval and its limits, and publishes it. */
  async result() {
    await card().getByRole("button", { name: "Read current result" }).click();
    await shown("Improved");
    await shown("The whole interval lies above zero.");
    await shown(
      `Visitors: ${given.units[0]} control, ${given.units[1]} tested`,
    );
    await shown(
      /^Difference per visitor, 95 % interval: €\d+\.\d\d to €\d+\.\d\d$/,
    );
    await shown("every refund was recorded before the readout");
    await shown(/^Refund rate: \d+(\.\d+)?%, at most 20% \(75 orders\)$/);
    await shown("Holds");
    await card().screenshot({ path: path.join(given.screens, "result.png") });
    await card()
      .getByRole("button", { name: "Publish the tested layout" })
      .click();
    await shown(
      /^Published on .+\. The limits are watched until .+; if one breaks, the layout before comes back\.$/,
    );
    await page
      .getByRole("region", { name: "Goals" })
      .getByText("The budget does not cover another step.")
      .waitFor();
    assert.equal(
      await card()
        .getByRole("button", { name: "Publish the tested layout" })
        .count(),
      0,
    );
  },
  /** Sees that the own later change stays, although a limit broke. */
  async changed() {
    await shown(
      /^You changed the layout after the publication\. Your change stays as it is; the watch ended on /,
    );
    await card().getByRole("button", { name: "Read current result" }).click();
    await shown("Taken back");
    await shown("A limit was broken after the layout was published.");
    await card().screenshot({ path: path.join(given.screens, "changed.png") });
  },
};

try {
  await experiments();
  await steps[step]();
  assert.deepEqual(failures, [], "The page raised an error");
  console.log("PASS journey step:", step);
} catch (error) {
  await page
    .screenshot({
      path: path.join(given.screens, `failed-${step}.png`),
      fullPage: true,
    })
    .catch(() => {});
  throw error;
} finally {
  await browser.close();
}
