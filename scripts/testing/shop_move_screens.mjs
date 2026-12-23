/** Two people move a shop in the browser: its owner in the Studio of both installations, the operator on the platform of the target; started by scripts/shop_move_screens.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const { shop, archive, axe, source, target } = JSON.parse(
  readFileSync(process.env.MOVE_FIXTURE, "utf8"),
);
for (const host of [source, target])
  assert.match(host.base, /^https:\/\/127\.0\.0\.1:\d+$/, "Both run on loopback");
const browser = await chromium.launch();

// What everybody saw when a step did not come.
process.on("uncaughtException", async (error) => {
  console.error(error);
  const open = browser.contexts().flatMap((context) => context.pages());
  for (const [i, page] of open.entries())
    await page
      .screenshot({
        path: path.join(process.env.MOVE_ARTIFACTS, `failed-${i}.png`),
      })
      .catch(() => {});
  process.exit(1);
});

/** A person at one installation: a browser of their own, because both hosts share an address. */
async function person() {
  const context = await browser.newContext({
    locale: "de-DE",
    viewport: { width: 1280, height: 900 },
    acceptDownloads: true,
    ignoreHTTPSErrors: true,
  });
  const page = await context.newPage();
  page.setDefaultTimeout(30_000);
  return page;
}

/** Screenshot at two widths, no sideways scrolling, and no serious finding of axe inside `area`. */
async function looksRight(page, area, name) {
  // Not as a script element: the pages of an installation run none but their own.
  await page.evaluate(readFileSync(axe, "utf8"));
  const found = await page.evaluate(
    (selector) =>
      window.axe.run(selector, { resultTypes: ["violations"] }).then((r) =>
        r.violations
          .filter((v) => ["serious", "critical"].includes(v.impact))
          .map((v) => `${v.id}: ${v.nodes[0].html}`),
      ),
    area,
  );
  assert.deepEqual(found, [], `axe on ${name}`);
  const size = page.viewportSize();
  for (const width of [size.width, 390]) {
    await page.setViewportSize({ width, height: size.height });
    // The navigation of a wide window slides away.
    await page.waitForTimeout(600);
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    assert.ok(wide <= 0, `${name} scrolls sideways by ${wide} at ${width}`);
    await page.locator(area).screenshot({
      path: path.join(process.env.MOVE_ARTIFACTS, `${name}-${width}.png`),
    });
  }
  await page.setViewportSize(size);
}

async function studio(page, host, code) {
  const place = `${host.base}/?shop=${shop}`;
  await page.goto(`${place}#merchant`);
  await page.getByRole("textbox", { name: "E-Mail" }).fill(host.email);
  await page.getByRole("textbox", { name: /^Passwort/ }).fill(host.password);
  await page
    .getByRole("button", { name: "Anmelden", exact: true })
    .last()
    .click();
  if (code) {
    await page.locator('input[name="code"]').fill(code);
    await page.getByRole("button", { name: "Prüfen und anmelden" }).click();
  }
  await page.getByRole("button", { name: "Abmelden" }).waitFor();
  await page.goto(`${place}&studio=commerce&settings=move#merchant`);
  await page
    .getByRole("heading", { name: "Shop umziehen", level: 2 })
    .waitFor();
}

// The operator of the target reads the key of the installation.
const operator = await person();
await operator.goto(`${target.base}/#platform`);
await operator
  .getByRole("textbox", { name: "E-Mail" })
  .fill(target.operator.email);
await operator
  .getByRole("textbox", { name: "Passwort" })
  .fill(target.operator.password);
await operator.getByRole("button", { name: "Anmelden", exact: true }).click();
await operator.getByRole("button", { name: "Umziehende Shops" }).click();
await operator.getByText("Kein Shop zieht um.").waitFor();
const key = await operator.getByTestId("installation-key").innerText();
assert.match(key, /^[0-9a-f]{64}-[0-9a-f]{8}$/);

// The owner freezes the shop. A code that was used does not count again.
const owner = await person();
const [first, second] = source.codes;
await studio(owner, source, first);
await owner.getByLabel(/^Schlüssel der Ziel-Installation/).fill(key);
await owner.getByLabel(/^Tage, die die gesperrte Kopie/).fill("14");
async function freeze(code) {
  await owner.getByLabel(/^Code deines zweiten Faktors/).fill(code);
  await owner.getByRole("button", { name: "Einfrieren und packen" }).click();
  await owner
    .getByRole("dialog", { name: "Shop jetzt einfrieren?" })
    .getByRole("button", { name: "Einfrieren und packen" })
    .click();
}
await looksRight(owner, ".settings-body", "owner-start");
await freeze(first);
await owner
  .getByText("Der Code deines zweiten Faktors ist falsch oder schon benutzt.")
  .waitFor();
await freeze(second);
await owner.getByRole("heading", { name: "Das Archiv ist fertig" }).waitFor();
const fingerprint = await owner
  .getByLabel(/^Fingerabdruck des Archivs/)
  .inputValue();
const loading = owner.waitForEvent("download");
await owner.getByRole("button", { name: "Archiv laden" }).click();
const file = await loading;
assert.match(file.suggestedFilename(), /\.veyndo-move$/);
await file.saveAs(archive);
await looksRight(owner, ".settings-body", "owner-ready");

// The operator takes the file in and gets the arrival code.
await operator.getByLabel(/^Archiv/).setInputFiles(archive);
await operator.getByLabel(/^Fingerabdruck des Archivs/).fill(fingerprint);
await operator.getByLabel(/^E-Mail-Adresse des Inhabers/).fill(target.email);
await operator.getByRole("button", { name: "Senden und prüfen" }).click();
await operator.getByText("Angekommen, noch nicht geöffnet").waitFor();
const arrivalCode = await operator
  .getByLabel(/^Ankunftscode für die Quelle/)
  .inputValue();
await looksRight(operator, ".platform-page", "operator-arrived");
const openingField = operator.getByLabel(/^Öffnungscode der Quelle/);
const openShop = operator.getByRole("button", { name: "Shop öffnen" });
await openingField.fill(arrivalCode);
await openShop.click();
await operator.getByText(/This is not the opening code of this move/).waitFor();

// The owner lets go and reads the opening code.
await owner.getByLabel(/^Ankunftscode des Ziels/).fill(arrivalCode);
await owner.getByRole("button", { name: "Shop übergeben" }).click();
await owner.getByRole("heading", { name: "Der Shop ist umgezogen" }).waitFor();
const openingCode = await owner
  .getByLabel(/^Öffnungscode für das Ziel/)
  .inputValue();
await owner.getByText(/Die gesperrte Kopie bleibt hier bis/).waitFor();
assert.equal(
  await owner.getByRole("button", { name: "Umzug zurücknehmen" }).count(),
  0,
);
await looksRight(owner, ".settings-body", "owner-gone");

// The operator opens it, and the owner sees at the target what has to be connected again.
await openingField.fill(openingCode);
await openShop.click();
await operator.getByText("Geöffnet", { exact: true }).waitFor();

// The Activity tells what each step was about; on a phone its fingerprints have a column of their own to break in.
await operator.getByRole("button", { name: "Aktivität" }).click();
const opened = operator
  .getByTestId("protocol-table")
  .locator("tr", { hasText: `Fingerabdruck des Archivs: ${fingerprint}` })
  .first();
await opened.waitFor();
await looksRight(operator, ".platform-page", "operator-activity");
await operator.setViewportSize({ width: 390, height: 900 });
const { width, height } = await opened.evaluate((row) => ({
  width: row.lastElementChild.getBoundingClientRect().width,
  height: row.getBoundingClientRect().height,
}));
assert.ok(
  width >= 200 && height <= 250,
  `details ${width} wide, row ${height} high`,
);
await operator.setViewportSize({ width: 1280, height: 900 });

const arrived = await person();
await studio(arrived, target);
await arrived
  .getByRole("heading", { name: "Was zurückgeblieben ist" })
  .waitFor();
const step = arrived.locator("li", { hasText: "Integrationsschlüssel" });
await step.getByText("Offen", { exact: true }).waitFor();
await looksRight(arrived, ".settings-body", "owner-arrived");
await browser.close();
console.log(
  "PASS Studio and platform lead two people through the whole move in German, at 1280 and 390 pixels, without a serious finding of axe",
);
