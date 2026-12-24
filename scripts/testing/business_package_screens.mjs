/** Owners take a business from one installation to another in Studio: `pack` looks at everything that would leave and downloads it, `read` looks at what would arrive in English, `take` agrees to everything that arrives, imports, releases it and builds its page, `online` puts that page on the storefront; started by scripts/business_package_screens.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const given = JSON.parse(process.env.PACKAGE_FIXTURE);
const picture = (name) =>
  path.join(process.env.PACKAGE_ARTIFACTS, `${name}.png`);
for (const host of [given.source, given.target])
  assert.match(
    host.base,
    /^https:\/\/127\.0\.0\.1:\d+$/,
    "Both run on loopback",
  );
const english = process.env.PACKAGE_STEP === "read";
/** The words of the screen in the language of its reader. */
const say = (en, de) => (english ? en : de);
const browser = await chromium.launch();
const page = await (
  await browser.newContext({
    locale: say("en-GB", "de-DE"),
    viewport: { width: 1280, height: 900 },
    acceptDownloads: true,
    ignoreHTTPSErrors: true,
  })
).newPage();
page.setDefaultTimeout(30_000);
const card = page.locator("section.vy-card", {
  has: page.getByRole("heading", {
    name: say("Business as files", "Geschäft als Dateien"),
    level: 2,
  }),
});

/** Screenshot at two widths, no sideways scrolling, and no serious finding of axe inside the card. */
async function looksRight(name) {
  // Not as a script element: the pages of an installation run none but their own.
  await page.evaluate(readFileSync(given.axe, "utf8"));
  const found = await card.evaluate((area) =>
    window.axe
      .run(area, { resultTypes: ["violations"] })
      .then((r) =>
        r.violations
          .filter((v) => ["serious", "critical"].includes(v.impact))
          .map((v) => `${v.id}: ${v.nodes[0].html}`),
      ),
  );
  assert.deepEqual(found, [], `axe on ${name}`);
  const size = page.viewportSize();
  for (const width of [size.width, 390]) {
    await page.setViewportSize({ width, height: size.height });
    // The navigation of a wide window slides away.
    await page.waitForTimeout(600);
    // The page scrolls inside the window, so the picture needs a window as tall as the card.
    const { height } = await card.boundingBox();
    await page.setViewportSize({ width, height: Math.ceil(height) + 400 });
    await card.scrollIntoViewIfNeeded();
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    assert.ok(wide <= 0, `${name} scrolls sideways by ${wide} at ${width}`);
    // The place of a field in a contract is one long word.
    const cut = await card.evaluate((area) =>
      [...area.querySelectorAll("dt, dd")]
        .filter((word) => word.scrollWidth > word.clientWidth)
        .map((word) => word.textContent),
    );
    assert.deepEqual(cut, [], `${name} cuts words off at ${width}`);
    await card.screenshot({ path: picture(`${name}-${width}`) });
  }
  await page.setViewportSize(size);
}

async function studio({ base, shop }) {
  const place = `${base}/?shop=${shop}`;
  await page.goto(`${place}#merchant`);
  await page
    .getByRole("textbox", { name: say("Email", "E-Mail") })
    .fill(`${shop}@example.test`);
  await page
    .getByRole("textbox", { name: say(/^Password/, /^Passwort/) })
    .fill(given.password);
  await page
    .getByRole("button", { name: say("Sign in", "Anmelden"), exact: true })
    .last()
    .click();
  await page
    .getByRole("button", { name: say("Sign out", "Abmelden") })
    .waitFor();
  await page.goto(`${place}&studio=environments#merchant`);
  await card.waitFor();
}

async function pack() {
  await studio(given.source);
  await card.getByLabel(/^Herausgeber/).fill("werkstatt");
  await card.getByLabel(/^Kurzname/).fill("bench-day");
  await card.getByLabel(/^Titel/).fill("A day at the bench");
  await card
    .getByLabel(/^Was das Geschäft leistet/)
    .fill("Place, helmet and access");
  await card
    .getByLabel(/^Inhaltssprache/)
    .selectOption({ label: "Deutsch (Deutschland)" });
  await card.getByLabel(/^Titel/).fill("Ein Tag an der Werkbank");
  await card.getByLabel(/^Lizenz/).fill("MIT");
  await card.getByRole("button", { name: "Zeigen, was gehen würde" }).click();
  await card
    .getByRole("heading", { name: /^Bestandteile, die gehen \(14\)/ })
    .waitFor();
  const download = card.getByRole("button", { name: "Dateien herunterladen" });
  assert.ok(
    await download.isDisabled(),
    "Nothing leaves while a place is open",
  );
  await card
    .getByText(/^Stellen ohne Entscheidung: \d+\. Vorher verlässt nichts/)
    .waitFor();
  // One part in full: the price waits for a decision, and what stays is named.
  await card.locator("summary", { hasText: "Workshop helmet" }).click();
  // An app shows every field of its contract, and the page is a part like the others.
  const app = card.locator('[data-unit="app:workshop_notes"]');
  await app.locator("summary").first().click();
  await app.getByText(/^Ihr Vertrag, der mitgeht \(\d+ Felder\)$/).click();
  await app.getByText("workshop.notes", { exact: true }).waitFor();
  await card
    .locator('[data-unit="surface:storefront"]')
    .getByText("Generierte Seite: Shop")
    .waitFor();
  await looksRight("pack-open");
  await card.getByLabel(/^Preise und Konditionen oben gelesen/).check();
  await card.getByLabel(/^Texte oben gelesen/).check();
  await card.getByText("Jede Stelle hat eine Entscheidung.").waitFor();
  await card.getByLabel(/^Ich habe alles oben gesehen/).check();
  const loading = page.waitForEvent("download");
  await download.click();
  const file = await loading;
  assert.equal(file.suggestedFilename(), "werkstatt-bench-day-1.0.0.zip");
  await file.saveAs(given.archive);
  await card.getByText(/ohne Signatur\. Entpacke sie/).waitFor();
  await looksRight("pack-done");
}

async function take() {
  await studio(given.target);
  await card.getByRole("tab", { name: "Übernehmen" }).click();
  await card
    .getByText("Diese Installation nimmt Pakete an von: werkstatt")
    .waitFor();
  // A folder with a changed price: the check explains it.
  await card.getByLabel("Oder ein Ordner").setInputFiles(given.changed);
  await card.getByText("16 Dateien eines Pakets gewählt").waitFor();
  await card.getByRole("button", { name: "Paket prüfen" }).click();
  await card
    .getByText(
      /^products\/.+\.json wurde geändert, nachdem das Paket erstellt war\.$/,
    )
    .waitFor();
  assert.equal(
    await card
      .getByRole("button", { name: "In die Sandbox übernehmen" })
      .count(),
    0,
  );
  await looksRight("take-refused");

  await card.getByLabel("ZIP-Datei").setInputFiles(given.signed);
  await card.getByText("16 Dateien eines Pakets gewählt").waitFor();
  await card.getByRole("button", { name: "Paket prüfen" }).click();
  await card.getByText("werkstatt hat genau diese Dateien signiert.").waitFor();
  const start = card.getByRole("button", { name: "In die Sandbox übernehmen" });
  assert.ok(await start.isDisabled(), "Nothing arrives before it is approved");
  await card.getByLabel(/^Ich gebe diese Berechtigungen frei/).check();
  assert.ok(await start.isDisabled(), "The contract is not approved yet");
  const contract = card.locator('[data-asks="contract"]');
  await contract.locator("summary", { hasText: "Werkzeug save" }).click();
  await contract.getByText("low", { exact: true }).waitFor();
  await contract
    .getByText("Ein Anschluss, den andere Apps aufrufen können")
    .waitFor();
  await contract.getByLabel("Ich gebe diese Vertragsangaben frei (2)").check();
  assert.ok(await start.isDisabled(), "The page is not approved yet");
  const sources = card.locator('[data-asks="code"]');
  await sources.locator("summary", { hasText: "Quelle src/App.tsx" }).click();
  await sources.getByText("Borrow a tool for the weekend").waitFor();
  await sources.getByLabel("Ich gebe diese Seitenquellen frei (3)").check();
  assert.ok(await start.isDisabled(), "The prices are not approved yet");
  await card.getByLabel(/^Ich gebe diese Preise und Konditionen frei/).check();
  await card
    .getByText("Es ruft keine fremde Adresse auf und schreibt an keine.")
    .waitFor();
  const inputs = card.getByRole("group", { name: "Werte deines Shops" });
  await inputs.getByLabel(/\(mail\)/).fill(given.mail);
  await inputs.getByLabel(/\(webhook\)/).fill("https://own.example.test/bell");
  await looksRight("take-review");
  await start.click();
  await card
    .getByText("Das Geschäft liegt in der Sandbox.", { exact: false })
    .waitFor();
  await card.getByText(/^Ausgeschaltet, bis du sie einschaltest: /).waitFor();
  await card
    .getByText(/^Baue diese Seiten nach der Veröffentlichung/)
    .waitFor();
  await looksRight("take-done");

  // Into the live shop by the release that every change takes.
  await card.getByRole("button", { name: "Änderungen zeigen" }).click();
  await page.getByText("Übernommenes Geschäft", { exact: true }).waitFor();
  await page.getByText("Preisregel", { exact: true }).waitFor();
  await page.screenshot({ path: picture("release-1280"), fullPage: true });
  await page.getByRole("button", { name: "Alle auswählen" }).click();
  await page.getByRole("button", { name: /^Auswahl veröffentlichen/ }).click();
  await page.getByText("Ausgewählte Änderungen veröffentlicht").waitFor();
  await card
    .getByText(
      "Aus einer anderen Installation: bench-day, Version 1.0.0, von werkstatt",
    )
    .first()
    .waitFor();
  // The page is there as its sources, and this shop has it built.
  const brought = card.locator('[data-page="storefront"]');
  await brought.getByText("Ihre Quellen lesen (3)").click();
  await brought.getByText("Borrow a tool for the weekend").waitFor();
  await brought.getByLabel(/^Name auf der Seite/).fill("Werkbank am Samstag");
  await looksRight("page-arrived");
  await brought.getByRole("button", { name: /^Seite bauen/ }).click();
  await brought
    .getByText(/^Die Qualitätsprüfung wartet auf den Start/)
    .waitFor();
  assert.equal(
    await brought
      .getByRole("button", { name: /^Diese Version online/ })
      .count(),
    0,
  );
}

/** The measured page goes online by the hand of a person. */
async function online() {
  await studio(given.target);
  const brought = card.locator('[data-page="storefront"]');
  await brought
    .getByText(/^Genau diese Version hat die Qualitätsprüfung bestanden/)
    .waitFor();
  await looksRight("page-measured");
  await brought.getByRole("button", { name: /^Diese Version online/ }).click();
  await brought.getByText("Online", { exact: true }).waitFor();
  await looksRight("page-online");
}

/** Another owner reads the same review in English before the installation has a page verifier. Nothing is approved. */
async function read() {
  await studio(given.reader);
  await card.getByRole("tab", { name: "Take over" }).click();
  await card.getByLabel("ZIP file").setInputFiles(given.signed);
  await card.getByText("16 files of a package chosen").waitFor();
  await card.getByRole("button", { name: "Check the package" }).click();
  await card.getByText("werkstatt signed exactly these files.").waitFor();
  await card
    .getByText(/^This installation has no page verifier, so nobody can build/)
    .waitFor();
  const contract = card.locator('[data-asks="contract"]');
  await contract.getByText("I approve these contract statements (2)").waitFor();
  await contract.locator("summary", { hasText: "Tool save" }).click();
  await contract.getByText("reversibility › kind", { exact: true }).waitFor();
  await contract.getByText("A port other apps can call").click();
  await contract.getByText("workshop.notes", { exact: true }).waitFor();
  const sources = card.locator('[data-asks="code"]');
  await sources.getByText("I approve these page sources (3)").waitFor();
  await sources.locator("summary", { hasText: "Source src/app.css" }).click();
  assert.ok(
    await card
      .getByRole("button", { name: "Import into the sandbox" })
      .isDisabled(),
    "Nothing arrives before it is approved",
  );
  await looksRight("read-review");
}

try {
  await { pack, read, take, online }[process.env.PACKAGE_STEP]();
} catch (error) {
  await page.screenshot({ path: picture("failed"), fullPage: true });
  throw error;
} finally {
  await browser.close();
}
