/** One owner takes a new version of the business over in Studio (`take`) or takes its release back (`back`), with the mouse on a wide window or with the keyboard alone on a phone; started by scripts/business_upgrade_screens.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const given = JSON.parse(process.env.UPGRADE_FIXTURE);
assert.match(given.base, /^https:\/\/127\.0\.0\.1:\d+$/, "It runs on loopback");
const German = given.locale === "de-DE";
/** The words of the screen in the language of this owner. */
const say = (german, spanish) => (German ? german : spanish);
const picture = (name) =>
  path.join(process.env.UPGRADE_ARTIFACTS, `${name}-${given.width}.png`);

const browser = await chromium.launch();
const page = await (
  await browser.newContext({
    locale: given.locale,
    viewport: { width: given.width, height: 900 },
    ignoreHTTPSErrors: true,
  })
).newPage();
page.setDefaultTimeout(30_000);

/** Moves on with Tab until `target` has the focus. */
async function reach(target) {
  await target.waitFor();
  for (let step = 0; step < 400; step++) {
    if (await target.evaluate((element) => element === document.activeElement))
      return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reaches ${target}`);
}
const alone = given.hand === "keyboard";
/** Everything an owner does here, with the mouse or with the keyboard alone. */
const hand = {
  async press(target, key = "Enter") {
    if (!alone) return target.click();
    await reach(target);
    await page.keyboard.press(key);
  },
  async write(target, text) {
    if (!alone) return target.fill(text);
    await reach(target);
    await page.keyboard.type(text);
  },
  tick: (target) => hand.press(target, "Space"),
  /** Tab stops at the chosen one of a group; the arrows go on from there. */
  async choose(group, name) {
    const wanted = group.getByRole("radio", { name });
    if (!alone) return wanted.check();
    const chosen = group.getByRole("radio", { checked: true });
    await reach(
      (await chosen.count()) ? chosen : group.getByRole("radio").first(),
    );
    if (!(await chosen.count())) await page.keyboard.press("Space");
    while (!(await wanted.isChecked())) await page.keyboard.press("ArrowDown");
  },
  /** The arrows change from one tab to the next. */
  async open(tab) {
    if (!alone) return tab.click();
    await reach(tab.locator("xpath=..").getByRole("tab", { selected: true }));
    await page.keyboard.press("ArrowRight");
    assert.equal(await tab.getAttribute("aria-selected"), "true");
  },
};

/** A picture, nothing that scrolls sideways, and no serious finding of axe inside `part`. */
async function looksRight(part, name) {
  // Not as a script element: the pages of an installation run none but their own.
  await page.evaluate(readFileSync(given.axe, "utf8"));
  const found = await part.evaluate((area) =>
    window.axe
      .run(area, { resultTypes: ["violations"] })
      .then((r) =>
        r.violations
          .filter((v) => ["serious", "critical"].includes(v.impact))
          .map((v) => `${v.id}: ${v.nodes[0].html}`),
      ),
  );
  assert.deepEqual(found, [], `axe on ${name}`);
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  assert.ok(wide <= 0, `${name} scrolls sideways by ${wide}`);
  const size = page.viewportSize();
  // The page scrolls inside the window, so the picture needs a window as tall as the part.
  const { height } = await part.boundingBox();
  await page.setViewportSize({ ...size, height: Math.ceil(height) + 400 });
  await part.scrollIntoViewIfNeeded();
  await part.screenshot({ path: picture(name) });
  await page.setViewportSize(size);
}

async function signedIn() {
  const place = `${given.base}/?shop=${given.shop}`;
  await page.goto(`${place}#merchant`);
  await hand.write(
    page.getByRole("textbox", { name: say("E-Mail", "Correo electrónico") }),
    given.email,
  );
  await hand.write(
    page.getByRole("textbox", { name: say(/^Passwort/, /^Contraseña/) }),
    given.password,
  );
  await hand.press(
    page
      .getByRole("button", {
        name: say("Anmelden", "Iniciar sesión"),
        exact: true,
      })
      .last(),
  );
  await page
    .getByRole("button", {
      name: say("Anmelden", "Iniciar sesión"),
      exact: true,
    })
    .last()
    .waitFor({ state: "detached" });
  await page.goto(`${place}&studio=environments#merchant`);
}

/** What the storefront tells a visitor about the product with the new text. */
async function visits(shown) {
  const visitor = await page.context().newPage();
  await visitor.goto(
    `${given.base}/products/${given.helmet}?shop=${given.shop}`,
  );
  await visitor
    .getByRole("heading", { name: say("Werkstatthelm", "Casco de taller") })
    .first()
    .waitFor();
  const text = visitor.getByText(given.text);
  if (shown) await text.first().waitFor();
  else assert.equal(await text.count(), 0, "The earlier text is back");
  await visitor.close();
}

async function take() {
  await signedIn();
  const card = page.locator("section.vy-card", {
    has: page.getByRole("heading", {
      name: say("Geschäft als Dateien", "Negocio en archivos"),
      level: 2,
    }),
  });
  await hand.open(
    card.getByRole("tab", { name: say("Übernehmen", "Adoptar") }),
  );
  // Which file it is, is asked by the system and not by the page.
  await card
    .getByLabel(say("ZIP-Datei", "Archivo ZIP"))
    .setInputFiles(given.archive);
  await hand.press(
    card.getByRole("button", {
      name: say("Paket prüfen", "Comprobar el paquete"),
    }),
  );
  await card
    .getByRole("heading", {
      name: say(
        "bench-day: von Version 1.0.0 auf 2.0.0",
        "bench-day: de la versión 1.0.0 a la 3.0.0",
      ),
    })
    .waitFor();
  await card
    .getByText(
      say(
        `Übernommen: 4. Deine Fassung bleibt: 1. Wartet auf dich: ${given.waits}.`,
        `Incorporado: 4. Se queda tu versión: 1. Pendiente de ti: ${given.waits}.`,
      ),
    )
    .waitFor();
  // The shop answered the values of its own with the first version.
  await card
    .getByText(
      say(
        /^Dein Shop behält die Werte.*: mail, webhook$/,
        /^Tu tienda conserva los valores.*: mail, webhook$/,
      ),
    )
    .waitFor();
  const start = card.getByRole("button", {
    name: say("In die Sandbox übernehmen", "Importar al entorno de pruebas"),
  });
  assert.equal(await start.count(), 0, "Nothing arrives before it is decided");
  const waits = card.getByRole("region", {
    name: say("Wartet auf dich", "Pendiente de ti"),
  });
  assert.equal(
    await waits
      .getByText(
        say(
          "Preise, Steuern und Bedingungen werden nie zusammengeführt. Wähle eine Seite.",
          "Los precios, impuestos y condiciones nunca se combinan. Elige uno.",
        ),
      )
      .count(),
    given.waits,
  );
  const amount = waits.locator('[data-unit="promotion:first_day"]');
  const own = amount.getByRole("radio", {
    name: say(/^Dein Shop/, /^Tu tienda/),
  });
  assert.ok(
    await own.isChecked(),
    "The own amount stays until somebody chooses",
  );
  await looksRight(card, "upgrade-review");
  if (!German) {
    for (const unit of await waits.locator("[data-unit]").all())
      await hand.choose(unit, /^Origen/);
  }
  await hand.press(
    card.getByRole("button", {
      name: say("Mit dieser Auswahl prüfen", "Comprobar con esta selección"),
    }),
  );
  await waits.waitFor({ state: "detached" });
  await card
    .getByText(
      say(
        "Übernommen: 4. Deine Fassung bleibt: 2. Wartet auf dich: 0.",
        "Incorporado: 6. Se queda tu versión: 1. Pendiente de ti: 0.",
      ),
    )
    .waitFor();
  await looksRight(card, "upgrade-decided");
  await hand.press(start);
  await card
    .getByText(
      say(
        "Das Geschäft liegt in der Sandbox.",
        "El negocio está en el entorno",
      ),
      { exact: false },
    )
    .waitFor();

  await hand.press(
    card.getByRole("button", {
      name: say("Änderungen zeigen", "Mostrar los cambios"),
    }),
  );
  await hand.press(
    page.getByRole("button", {
      name: say("Alle auswählen", "Seleccionar todo"),
    }),
  );
  await visits(false);
  await hand.press(
    page.getByRole("button", {
      name: say(/^Auswahl veröffentlichen/, /^Publicar selección/),
    }),
  );
  await page
    .getByText(
      say("Ausgewählte Änderungen veröffentlicht", "Selección publicada"),
    )
    .waitFor();
  await card
    .getByText(
      say(
        "Aus einer anderen Installation: bench-day, Version 2.0.0, von werkstatt",
        /bench-day, versión 3\.0\.0, de werkstatt/,
      ),
    )
    .waitFor();
  await visits(true);
}

async function back() {
  await signedIn();
  await hand.press(
    page
      .getByRole("button", {
        name: say("Zurücknehmen", "Revertir"),
        exact: true,
      })
      .first(),
  );
  const view = page.getByRole("region", {
    name: say(
      /^Veröffentlichung vom .* zurücknehmen$/,
      /^Revertir la publicación del /,
    ),
  });
  const app = view.locator('[data-unit="app:workshop_notes"]');
  if (German) {
    // The app noted a place down, which the version before does not know.
    await app
      .getByText(/^Einträge mit einem Wert in notes › place,.*: 1\./)
      .waitFor();
    await view.getByText(/^Erledigte Abläufe, die es bleiben: 1\./).waitFor();
    await looksRight(view, "take-back-review");
    await hand.choose(app, "Zurückgehen und die Werte löschen");
    await hand.press(
      view.getByRole("button", { name: "Mit dieser Auswahl prüfen" }),
    );
  } else {
    await view
      .getByText("workshop-day vuelve a venderse en la versión 1.0.0")
      .waitFor();
    await view
      .getByText(/^Carritos abiertos en los que hay que añadir la oferta.*: 1$/)
      .waitFor();
    await view
      .getByText(
        /^1 acuerdo abierto permanece en workshop-day, versión 2\.0\.0/,
      )
      .first()
      .waitFor();
    await looksRight(view, "take-back-review");
  }
  await hand.press(
    view.getByRole("button", {
      name: say(/^Freigeben und zurücknehmen: /, /^Aprobar y revertir: /),
    }),
  );
  await page
    .getByText(
      say(
        /^Die Veröffentlichung wurde zurückgenommen/,
        /^La publicación se revirtió/,
      ),
    )
    .waitFor();
  await page
    .getByText(
      say(
        "Aus einer anderen Installation: bench-day, Version 1.0.0, von werkstatt",
        /bench-day, versión 1\.0\.0, de werkstatt/,
      ),
    )
    .waitFor();
  await page.screenshot({ path: picture("taken-back"), fullPage: true });
  await visits(false);
}

try {
  await { take, back }[given.step]();
} catch (error) {
  await page.screenshot({ path: picture("failed"), fullPage: true });
  throw error;
} finally {
  await browser.close();
}
