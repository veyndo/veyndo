/**
 * From a Glass proposal to the published page, with a person's edits in between:
 * - the request picked in the generated page reaches the section of the designer it names, also out of the live shop
 * - a heading a person writes while the proposal waits stays when the proposal is applied
 * - a heading both sides wrote waits with both values, and the person's choice is what customers see
 * The model answers, the start page and the shop come from scripts/testing/glass_proposal_suite.py.
 */
import assert from "node:assert/strict";
import fs from "node:fs";

type Section = { heading: string; story: string };
type Fixture = {
  base: string;
  shop: { id: string; email: string; password: string; token: string };
  /** What the model answers, by the request it answers. */
  answers: Record<string, Section>;
  start: Section;
  summaryOut: string;
};

/** The shop's main content language; Studio itself speaks German here. */
const LANGUAGE = "en-GB";
const headings = ["Heading of a person", "Second heading of a person"];

/** The one section of the home page as the server stores it, in the live shop or a sandbox. */
async function saved(fixture: Fixture, tenant: string): Promise<Section> {
  const response = await fetch(
    `${fixture.base}/api/apps/site_builder/actions/editor_pages`,
    {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${fixture.shop.token}`,
        "x-tenant": tenant,
      },
      body: JSON.stringify({ id: "home" }),
    },
  );
  const answer = await response.json();
  assert.equal(response.status, 200, JSON.stringify(answer));
  const [block] = answer.elements[0].content.blocks;
  return { heading: block.text[LANGUAGE], story: block.rich[LANGUAGE][0].text };
}

async function signIn(page: any, { base, shop }: Fixture) {
  await page.goto(`${base}/?shop=${shop.id}#merchant`);
  await page.getByRole("textbox", { name: "E-Mail" }).fill(shop.email);
  await page.getByRole("textbox", { name: /^Passwort/ }).fill(shop.password);
  await page
    .getByRole("button", { name: "Anmelden", exact: true })
    .last()
    .click();
  await page.getByRole("button", { name: "Abmelden" }).waitFor();
}

/** Picks the brand region in the merchant preview of the generated page and sends the request to the designer. */
async function sendFromGlass(
  page: any,
  { base, shop }: Fixture,
  request: string,
) {
  await page.goto(`${base}/?shop=${shop.id}&studio=modularCommerce#merchant`);
  const preview = page.locator('[data-testid="isolated-glass-iframe"]');
  await preview.waitFor();
  const frame = preview.contentFrame();
  await frame.locator('[data-region="brandHero"]').click();
  await preview.evaluate((element: Element) =>
    element.scrollIntoView({ block: "center" }),
  );
  await frame.locator("#studio-input").fill(request);
  await frame.locator("#studio-submit").click();
  await page.locator('[data-testid="studio-proposal-send-btn"]').click();
}

async function writeHeading(page: any, value: string) {
  const tools = page.getByRole("complementary", {
    name: "Bearbeitungswerkzeuge",
  });
  await tools.getByRole("tab", { name: "Bearbeiten" }).click();
  await tools
    .getByRole("combobox", { name: "Inhaltssprache" })
    .first()
    .selectOption({ index: 0 });
  await tools.getByRole("textbox", { name: "Titel" }).last().fill(value);
  await tools.getByRole("tab", { name: "Agent" }).click();
}

const proposed = (page: any, summary: string) =>
  page.locator(".designer-variants article").filter({ hasText: summary });

async function main() {
  const path = process.env.GLASS_FIXTURE;
  assert.ok(path, "GLASS_FIXTURE path env var required");
  const fixture = JSON.parse(fs.readFileSync(path, "utf8")) as Fixture;
  const { base, shop, answers } = fixture;
  assert.match(base, /^http:\/\/127\.0\.0\.1:\d+$/, "loopback base required");
  const { chromium } = await import(process.env.BROWSER_MODULE!);
  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({
    locale: "de-DE",
    viewport: { width: 1440, height: 1000 },
  });
  const page = await context.newPage();
  page.setDefaultTimeout(20000);
  const [first, second] = Object.keys(answers);
  try {
    await signIn(page, fixture);

    // The request starts in the live shop; opening a private draft takes it along to the section it names.
    await sendFromGlass(page, fixture, first);
    await page
      .getByRole("button", { name: "Privaten Entwurf erstellen und weiter" })
      .click();
    const notice = page.getByRole("region", {
      name: "Auftrag von der generierten Seite",
    });
    await notice.waitFor();
    await page.getByRole("button", { name: "Einführung überspringen" }).click();
    assert.equal(await notice.getAttribute("data-target"), "section");
    const stage = await page.evaluate(
      (key: string) => sessionStorage.getItem(key),
      `veyndo-studio-environment:${shop.id}`,
    );
    assert.ok(stage && stage !== shop.id, "the draft is private");
    const agent = page.locator(".designer-agent-workspace");
    assert.equal(
      await agent
        .getByRole("textbox", { name: "Was möchtest du ändern?" })
        .inputValue(),
      first,
    );
    await agent.getByRole("button", { name: "Vorschlag vorbereiten" }).click();
    await proposed(page, first).waitFor();

    // While the proposal waits, the person writes another heading.
    await writeHeading(page, headings[0]);
    await agent
      .getByText("Deine Änderungen bleiben, der Vorschlag kommt hinzu.")
      .waitFor();
    await proposed(page, first)
      .getByRole("button", { name: "In Sandbox übernehmen" })
      .click();
    await proposed(page, first).waitFor({ state: "detached" });
    const afterFirst = await saved(fixture, stage);
    assert.deepEqual(
      afterFirst,
      { heading: headings[0], story: answers[first].story },
      "the heading of the person and the paragraph of the AI",
    );

    await agent
      .getByText("Deine Änderungen bleiben, der Vorschlag kommt hinzu.")
      .waitFor();

    // Both sides write the heading: nothing is saved until the person chose, and both values are shown.
    const canvas = page.locator(".designer-layout iframe").contentFrame();
    await canvas.getByRole("heading", { name: headings[0] }).click();
    await agent
      .getByRole("textbox", { name: "Was möchtest du ändern?" })
      .fill(second);
    await agent.getByRole("button", { name: "Vorschlag vorbereiten" }).click();
    await proposed(page, second).waitFor();
    await writeHeading(page, headings[1]);
    await proposed(page, second)
      .getByRole("button", { name: "In Sandbox übernehmen" })
      .click();
    const conflict = proposed(page, second).getByRole("group");
    await conflict.waitFor();
    const shown = await conflict.innerText();
    assert.ok(shown.includes(headings[1]), shown);
    assert.ok(shown.includes(answers[second].heading), shown);
    assert.equal((await saved(fixture, stage)).story, answers[first].story);
    await conflict.getByRole("radio", { name: /^Deine Fassung/ }).check();
    await proposed(page, second)
      .getByRole("button", { name: "Mit dieser Auswahl übernehmen" })
      .click();
    await proposed(page, second).waitFor({ state: "detached" });

    // Customers still see the page from the start until the merchant publishes the draft.
    assert.deepEqual(await saved(fixture, shop.id), fixture.start);
    await page.goto(`${base}/?shop=${shop.id}&studio=environments#merchant`);
    await page.getByRole("button", { name: "Änderungen prüfen" }).click();
    const changes = page
      .locator(".release-change")
      .filter({ hasText: "site_builder" })
      .getByRole("checkbox");
    await changes.first().waitFor();
    for (const change of await changes.all()) await change.check();
    await page
      .getByRole("button", { name: /^Auswahl veröffentlichen/ })
      .click();
    await page
      .getByRole("status")
      .filter({ hasText: "Ausgewählte Änderungen veröffentlicht" })
      .waitFor();

    const buyer = await (
      await browser.newContext({ locale: "de-DE" })
    ).newPage();
    buyer.setDefaultTimeout(20000);
    await buyer.goto(`${base}/?shop=${shop.id}`);
    const section = buyer.locator('[data-block-id="hero"]');
    await section.waitFor();
    const published = {
      heading: await section.getByRole("heading", { level: 2 }).innerText(),
      story: await section.locator("p").first().innerText(),
    };
    assert.deepEqual(
      published,
      { heading: headings[1], story: answers[second].story },
      "customers see the heading of the person and the paragraph of the AI",
    );
    fs.writeFileSync(
      fixture.summaryOut,
      JSON.stringify({ headings, afterFirst, conflict: shown, published }),
    );
  } catch (error) {
    const shot = process.env.JOURNEY_SHOT;
    if (shot) await page.screenshot({ path: shot, fullPage: true });
    throw error;
  } finally {
    await browser.close();
  }
}

await main();
