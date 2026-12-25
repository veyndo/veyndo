/** Opens the measured Studio screens in Chromium at desk and phone width and compares the places of their elements; started by scripts/studio_layout.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const fixture = JSON.parse(readFileSync(process.env.LAYOUT_FIXTURE, "utf8"));
assert.match(fixture.base, /^https:\/\/127\.0\.0\.1:\d+$/, "Runs on loopback");
const only = process.argv.slice(2);
const SIZES = {
  desk: { width: 1440, height: 1000 },
  phone: { width: 390, height: 844 },
};

/** The places of all visible elements a locator finds, in the order of the page. */
async function places(locator) {
  await locator.first().waitFor();
  return locator.evaluateAll((all) =>
    all
      .map((e) => [e, e.getBoundingClientRect()])
      .filter(([, r]) => r.width > 1 && r.height > 1)
      .map(([e, r]) => ({
        left: r.left,
        right: r.right,
        top: r.top,
        bottom: r.bottom,
        middle: (r.top + r.bottom) / 2,
        width: r.width,
        height: r.height,
        text: (e.getAttribute("aria-label") || e.textContent || "").trim(),
      })),
  );
}
const place = async (locator) => (await places(locator))[0];
/** All places share `side` up to a rounding of the browser. */
function shareLine(name, side, found, tolerance = 1.5) {
  const values = found.map((p) => p[side]);
  const spread = Math.max(...values) - Math.min(...values);
  assert.ok(spread <= tolerance, `${name}: ${side} differs by ${spread}px`);
}
function apart(name, upper, lower, least = 8) {
  const gap = lower.top - upper.bottom;
  assert.ok(gap >= least, `${name}: only ${gap}px between the two`);
}
/** The whole element is inside the window and nothing lies over it or cuts it off: the middle of each edge answers to a click. */
async function inSight(name, locator) {
  await locator.first().waitFor();
  const hidden = await locator.first().evaluate((e) => {
    const r = e.getBoundingClientRect();
    const x = (r.left + r.right) / 2,
      y = (r.top + r.bottom) / 2;
    return [
      [x, r.top + 3],
      [x, r.bottom - 3],
      [r.left + 3, y],
      [r.right - 3, y],
    ].filter(([x, y]) => {
      const hit = document.elementFromPoint(x, y);
      return !e.contains(hit);
    });
  });
  assert.deepEqual(hidden, [], `${name} is cut off`);
}
/** Every tick box of `area` stands left of its label, at the height of its first line or of its middle. */
async function boxesBesideLabels(name, area) {
  const off = await area
    .locator("label:has(> input[type=checkbox])")
    .evaluateAll((labels) =>
      labels.flatMap((label) => {
        const box = label.querySelector("input").getBoundingClientRect();
        const words = [...label.childNodes].find(
          (n) =>
            n.textContent.trim() &&
            !(n.nodeType === 1 && n.classList.contains("sr-only")),
        );
        if (!words || box.width < 2) return [];
        const range = document.createRange();
        range.selectNodeContents(words);
        const lines = range.getClientRects(),
          first = lines[0],
          whole = range.getBoundingClientRect();
        const y = (box.top + box.bottom) / 2;
        const beside =
          box.right <= first.left &&
          Math.min(
            Math.abs(y - (first.top + first.bottom) / 2),
            Math.abs(y - (whole.top + whole.bottom) / 2),
          ) <= 5;
        return beside ? [] : [label.textContent.trim()];
      }),
    );
  assert.deepEqual(off, [], `${name}: tick boxes apart from their label`);
}
/** The words of the found elements that are broken in the middle over two lines. Names and numbers may break after a hyphen where `hyphens` says so. */
const brokenWords = (locator, hyphens = false) =>
  locator.evaluateAll((all, hyphens) => {
    const words = hyphens ? /[^\s-]+-?/g : /\S+/g;
    return all.flatMap((node) => {
      const walk = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      const broken = [];
      while (walk.nextNode())
        for (const word of walk.currentNode.data.matchAll(words)) {
          const range = document.createRange();
          range.setStart(walk.currentNode, word.index);
          range.setEnd(walk.currentNode, word.index + word[0].length);
          const lines = [...range.getClientRects()].map((r) =>
            Math.round(r.top),
          );
          if (new Set(lines).size > 1) broken.push(word[0]);
        }
      return broken;
    });
  }, hyphens);

/** The found elements whose words take more than one line, with the height they take. */
const brokenLines = (locator) =>
  locator.evaluateAll((all) =>
    all.flatMap((node) => {
      const range = document.createRange();
      range.selectNodeContents(node);
      const lines = [...range.getClientRects()].filter((r) => r.width > 1);
      const apart =
        Math.max(...lines.map((r) => r.bottom)) -
        Math.min(...lines.map((r) => r.top));
      return apart > 26 ? [`${node.textContent.trim()}: ${apart}px`] : [];
    }),
  );

const main = (page) => page.locator(".studio-main");
const button = (page, name) =>
  main(page).getByRole("button", { name, exact: true }).first();
/** A tab of a wide window is an option of a select on a phone. */
async function part(page, name) {
  const tab = page.getByRole("tab", { name, exact: true });
  await tab
    .or(main(page).locator("option", { hasText: name }))
    .first()
    .waitFor({ state: "attached" });
  if (await tab.isVisible()) return tab.click();
  const choice = main(page)
    .locator("select")
    .filter({ has: page.locator("option", { hasText: name }) })
    .first();
  await choice.selectOption({ label: name });
}
/** The fields with these labels stand in one row: their words on one line, their controls on another, all of one height. */
async function fieldsShareLines(name, area, labels) {
  const words = [],
    controls = [];
  for (const label of labels) {
    const control = area.getByLabel(label, { exact: true }).first();
    controls.push(await place(control));
    words.push(
      await control.evaluate((e) => {
        const text = document.createTreeWalker(
          e.labels[0],
          NodeFilter.SHOW_TEXT,
        );
        while (text.nextNode() && !text.currentNode.textContent.trim());
        const range = document.createRange();
        range.selectNode(text.currentNode);
        return { top: range.getBoundingClientRect().top };
      }),
    );
  }
  shareLine(`${name}, labels`, "top", words);
  shareLine(`${name}, controls`, "top", controls);
  shareLine(`${name}, controls`, "height", controls);
}

async function head(page) {
  const intro = page.locator(".page-intro");
  apart(
    "The description and the actions of a page",
    await place(intro.locator("p").last()),
    await place(intro.locator(":scope > .vy-button")),
  );
}
async function listTools(page, size) {
  const tools = page.locator(".agent-grid-toolbar, .agent-grid-controls");
  const columns = page.getByText("Columns", { exact: true });
  const filter = await place(
    page.getByRole("button", { name: /^Filters?/ }).first(),
  );
  const own = await place(columns);
  if (Math.abs(own.middle - filter.middle) < 30)
    shareLine("The tools of a list", "middle", [own, filter]);
  await tools.first().waitFor();
  await columns.click();
  const menu = page.locator(".agent-grid-column-list").locator("..");
  await boxesBesideLabels("The columns menu", menu);
  for (const last of ["Compact rows", "Reset view"])
    await inSight(last, menu.getByText(last, { exact: true }));
}

const inLanguage = (page, locale) =>
  page
    .getByRole("banner")
    .getByRole("combobox")
    .filter({ has: page.locator('option[value="es-ES"]') })
    .selectOption(locale);
/** German has the longer words. */
const inGerman = (page) => inLanguage(page, "de-DE");
/** The page keeps a distance from the frame of Studio, on its left and above its heading. */
async function pageMargin(page, name) {
  const heading = main(page).getByRole("heading", { level: 1, name });
  const words = await place(heading);
  const frame = await place(main(page));
  assert.ok(
    words.left - frame.left >= 16 && words.top - frame.top >= 16,
    `${name} stands ${words.left - frame.left}px from the left and ${words.top - frame.top}px from the top`,
  );
}

/** Each of the steps opens a dialog that stays inside the window; its words are whole in every language. */
async function stepDialogs(page, area, steps) {
  for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
    await inLanguage(page, locale);
    for (const step of steps) {
      await area.getByRole("button", { name: step[locale] }).first().click();
      const dialog = page.getByRole("dialog");
      const confirm = dialog
        .locator("button[data-tone=primary], .vy-button")
        .last();
      await confirm.waitFor();
      await dialog.locator("li, input").first().waitFor();
      const window = page.viewportSize();
      for (const part of await places(dialog.locator("p, li, input, button")))
        assert.ok(
          part.left >= 0 && part.right <= window.width,
          `${part.text} leaves the dialog (${locale})`,
        );
      assert.deepEqual(
        await brokenWords(dialog.locator("p, li, button"), true),
        [],
      );
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "detached" });
    }
  }
}
const recordRepayment = {
  "en-GB": /^Record repayment/,
  "de-DE": /^Rückzahlung erfassen/,
  "fr-FR": /^Enregistrer l’argent rendu/,
  "es-ES": /^Registrar dinero devuelto/,
};
const setOff = {
  "en-GB": /^Pay out and set off/,
  "de-DE": /^Auszahlen und verrechnen/,
  "fr-FR": /^Verser et compenser/,
  "es-ES": /^Pagar y compensar/,
};
/** What a partner paid back is opened, and nothing of the account leaves the area around it. */
async function partnerAccount(area) {
  const notes = area.locator("details", { has: area.page().locator("ul") });
  await notes.first().locator("summary").click();
  await notes.first().locator("li").first().waitFor();
  const frame = await place(area);
  for (const part of await places(area.locator("small, summary, li, button")))
    assert.ok(
      part.left >= frame.left - 1 && part.right <= frame.right + 1,
      `${part.text} leaves the account of the partner`,
    );
}

/** What is measured: the area of Studio, more of its address, the steps on it and the measurement itself. */
const checks = {
  overview: {
    area: "overview",
    run: async (page) => {
      const buttons = page.locator(".report-actions button");
      await buttons.nth(3).waitFor();
      for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
        await inLanguage(page, locale);
        await page.locator(`html[lang^="${locale.slice(0, 2)}"]`).waitFor();
        assert.deepEqual(
          await brokenLines(buttons),
          [],
          `A button of the reports takes two lines (${locale})`,
        );
        const frame = await place(page.locator(".report-actions"));
        for (const button of await places(buttons))
          assert.ok(
            button.left >= frame.left - 1 && button.right <= frame.right + 1,
            `${button.text} leaves the reports (${locale})`,
          );
      }
    },
  },
  orders: {
    area: "orders",
    run: async (page, size) => {
      await head(page);
      await listTools(page, size);
    },
  },
  customers: {
    area: "customers",
    run: async (page, size) => {
      await head(page);
      await listTools(page, size);
    },
  },
  newcustomer: {
    area: "customers",
    run: async (page) => {
      await button(page, "Add customer").click();
      const bar = page.locator(".settings-save-bar");
      await bar.waitFor();
      await main(page)
        .getByRole("textbox", { name: /^Email/ })
        .first()
        .focus();
      const behind = [];
      for (let stop = 0; stop < 20; stop++) {
        await page.keyboard.press("Tab");
        const name = await bar.evaluate((covering) => {
          const field = document.activeElement;
          if (!field.matches("input, select, textarea")) return "";
          const box = field.getBoundingClientRect();
          const drawn = document.elementFromPoint(
            box.x + box.width / 2,
            box.y + box.height / 2,
          );
          return covering.contains(drawn) ? field.labels[0].textContent : "";
        });
        if (name) behind.push(name);
      }
      assert.deepEqual(
        behind,
        [],
        "A field reached with the keyboard stands behind the save bar",
      );
    },
  },
  menu: {
    area: "orders",
    run: async (page, size) => {
      const menu = page.locator(".studio-sidebar");
      const reached = async (stops) => {
        let inside = 0;
        for (let stop = 0; stop < stops; stop++) {
          await page.keyboard.press("Tab");
          inside += await menu.evaluate((e) =>
            Number(e.contains(document.activeElement)),
          );
        }
        return inside;
      };
      if (size === SIZES.desk)
        return assert.ok(await reached(8), "The menu is reached with Tab");
      assert.equal(
        await reached(12),
        0,
        "The closed menu is reached with the Tab key",
      );
      const open = page.locator(".mobile-menu");
      assert.equal(await open.getAttribute("aria-expanded"), "false");
      await open.click();
      assert.equal(await open.getAttribute("aria-expanded"), "true");
      await inSight(
        "The first entry of the open menu",
        menu.getByRole("button", { name: "New conversation" }),
      );
      await open.focus();
      assert.ok(await reached(40), "The open menu is reached with Tab");
    },
  },
  owed: {
    area: "orders",
    more: `&entity=${fixture.rental}`,
    run: async (page) => {
      await page.locator("[data-obligation]").first().waitFor();
      await inGerman(page);
      const card = page.getByRole("region", { name: "Was noch offen ist" });
      const table = card.locator("table").first();
      await table.scrollIntoViewIfNeeded();
      const beyond = await table.evaluate((e) => ({
        scrolls: e.parentElement.scrollWidth - e.parentElement.clientWidth,
        outside: Math.max(
          ...[...e.querySelectorAll("td, button")].map(
            (part) =>
              part.getBoundingClientRect().right -
              e.parentElement.getBoundingClientRect().right,
          ),
        ),
      }));
      assert.ok(
        beyond.scrolls <= 0 && beyond.outside <= 0,
        `What is still to do is wider than its card: ${JSON.stringify(beyond)}`,
      );
      assert.deepEqual(await brokenWords(table.locator("button, td")), []);
    },
  },
  partners: {
    area: "modularCommerce",
    more: "&view=settlements",
    run: async (page) => {
      const shares = main(page).locator("table [role=list]");
      await shares.nth(1).waitFor();
      await partnerAccount(
        shares.filter({ has: page.locator("details") }).first(),
      );
      await stepDialogs(page, main(page), [recordRepayment, setOff]);
    },
  },
  owedback: {
    area: "orders",
    more: `&entity=${fixture.indebted}`,
    run: async (page) => {
      const card = page.getByRole("region", {
        name: "Partners after the payout",
      });
      await card.waitFor();
      await card.scrollIntoViewIfNeeded();
      await partnerAccount(card);
      await stepDialogs(page, main(page), [recordRepayment]);
    },
  },
  goodsback: {
    area: "orders",
    more: `&entity=${fixture.delivered}`,
    run: async (page) => {
      const opens = {
        "en-GB": "Goods came back",
        "de-DE": "Ware kam zurück",
        "fr-FR": "Marchandise rapportée",
        "es-ES": "La mercancía volvió",
      };
      await button(page, opens["en-GB"]).click();
      const form = main(page).locator("form:has(fieldset)");
      for (const locale of Object.keys(opens)) {
        await inLanguage(page, locale);
        await button(page, opens[locale]).waitFor();
        // A change of the language reads the order again and closes the form.
        if (!(await form.isVisible()))
          await button(page, opens[locale]).click();
        const numbers = form.getByRole("spinbutton");
        await numbers.nth(3).waitFor();
        await numbers.nth(2).fill("3");
        await numbers.nth(3).fill("2");
        await form.getByRole("combobox").selectOption("paid");
        await form.getByRole("status").getByRole("strong").waitFor();
        const frame = await place(form);
        for (const field of await places(form.locator("input, select, button")))
          assert.ok(
            field.left >= frame.left - 1 && field.right <= frame.right + 1,
            `${field.text} leaves the form (${locale})`,
          );
        assert.deepEqual(
          await brokenWords(form.locator("label, legend, button")),
          [],
        );
        assert.deepEqual(await brokenLines(form.locator("button")), []);
        const labels = await places(form.locator("fieldset label"));
        const fields = await places(numbers);
        for (const [index, field] of fields.entries())
          assert.ok(
            labels[index].right <= field.left &&
              labels[index].middle > field.top &&
              labels[index].middle < field.bottom,
            `${labels[index].text} does not stand beside its number (${locale})`,
          );
        apart("The numbers of an article", fields[0], fields[1]);
      }
    },
  },
  addresses: {
    area: "customers",
    more: `&entity=${encodeURIComponent(fixture.buyer)}`,
    run: async (page) => {
      const book = page.locator(".customer-address-book");
      const cards = book.locator("article");
      await cards.nth(2).waitFor();
      apart(
        "The heading and the first card of the address book",
        await place(book.locator(".section-heading")),
        await place(cards),
      );
      const marked = cards.filter({
        has: page.locator(".customer-address-badges span"),
      });
      assert.equal(await marked.count(), 2, "Two addresses are a default");
      for (const card of await marked.all())
        apart(
          "The hint about the default address and the address",
          await place(card.locator(".customer-address-badges")),
          await place(card.locator("address")),
        );
    },
  },
  agentpayments: {
    area: "agentPayments",
    run: (page) => pageMargin(page, "Agent payments"),
  },
  personalagents: {
    area: "personalAgents",
    run: (page) => pageMargin(page, "Personal agents"),
  },
  composer: {
    area: "assistant",
    run: async (page) => {
      const field = page.locator("#studio-message");
      const frame = await place(page.locator(".studio-composer").first());
      const [text, padding] = [
        await place(field),
        await field.evaluate((e) => {
          const look = getComputedStyle(e);
          return [look.paddingLeft, look.paddingTop].map(parseFloat);
        }),
      ];
      assert.ok(
        padding[0] >= 8 && padding[1] >= 6,
        `The message touches the frame of its field: ${padding}`,
      );
      assert.ok(
        text.left - frame.left >= 4 && text.top - frame.top >= 4,
        "The field of the message touches the frame of the composer",
      );
    },
  },
  appstudio: {
    area: "developers",
    more: `&build=${fixture.app}`,
    run: async (page) => {
      const bar = page.locator(".app-studio-toolbar");
      await bar.waitFor();
      await inGerman(page);
      await bar.getByText("Persönliche Empfehlungen").first().waitFor();
      const buttons = bar.locator(".vy-button");
      assert.ok((await buttons.count()) >= 3, "The buttons of App Studio");
      const preview = page.locator(".app-canvas-actions .vy-button");
      await inSight("The preview of App Studio", preview);
      assert.deepEqual(
        await brokenLines(buttons.or(preview)),
        [],
        "A button of App Studio takes two lines",
      );
      const frame = await place(bar);
      for (const button of await places(buttons))
        assert.ok(
          button.left >= frame.left && button.right <= frame.right + 1,
          `${button.text} leaves the toolbar of App Studio`,
        );
    },
  },
  order: {
    area: "orders",
    more: `&entity=${fixture.order}`,
    run: async (page) => {
      const rows = page.locator(".orders-items > div");
      await rows.nth(1).waitFor();
      shareLine(
        "The amounts of the items",
        "right",
        await places(rows.locator(":scope > :last-child")),
      );
      shareLine(
        "The quantities of the items",
        "right",
        await places(rows.locator(":scope > :nth-last-child(2)")),
      );
    },
  },
  files: {
    area: "productData",
    more: `&entity=${fixture.scarf}`,
    run: async (page, size) => {
      await part(page, "Attachments & downloads");
      const form = page.locator(".product-assets-form");
      if (size === SIZES.desk)
        await fieldsShareLines("The attachment", form, [
          "File",
          "Who gets the file",
        ]);
      const send = page.getByRole("button", { name: "Upload file" });
      apart(
        "The fields and the action of the attachment",
        await place(form.getByLabel("Who gets the file")),
        await place(send),
      );
      for (const name of [
        `care ${size.width} ${Date.now()}.pdf`,
        `a much longer size chart ${size.width} ${Date.now()}.pdf`,
      ]) {
        await form.getByLabel("Name").fill(name);
        await form.getByLabel("File", { exact: true }).setInputFiles({
          name,
          mimeType: "application/pdf",
          buffer: Buffer.from("%PDF-1.4\n%%EOF\n"),
        });
        await send.click();
        await page.getByText(name, { exact: true }).waitFor();
      }
      const rows = page.locator(".product-assets-form + .shared-columns > div");
      shareLine(
        "The actions of the files",
        "left",
        await places(rows.locator("button")),
      );
    },
  },
  variants: {
    area: "productData",
    more: `&entity=${fixture.coat}`,
    run: async (page) => {
      await part(page, "Variants");
      await page.getByRole("button", { name: /Colour: Night blue/ }).waitFor();
      assert.equal(
        await page.getByText(/color: (camel|night)/).count(),
        0,
        "A variant is titled with a key",
      );
    },
  },
  general: {
    area: "productData",
    more: `&entity=${fixture.coat}`,
    run: async (page, size) => {
      await part(page, "General");
      const area = page.locator(".product-editor, .catalog-workspace").first();
      const tight = await area
        .locator("textarea")
        .evaluateAll(
          (all) =>
            all.filter((e) => parseFloat(getComputedStyle(e).paddingLeft) < 8)
              .length,
        );
      assert.equal(tight, 0, "A text touches the frame of its field");
      if (size === SIZES.desk)
        await fieldsShareLines("The general facts", area, [
          "Name",
          "Product number",
        ]);
    },
  },
  history: {
    area: "productData",
    more: `&entity=${fixture.coat}`,
    run: async (page, size) => {
      await part(page, "General");
      await page
        .getByRole("textbox", { name: "Short description" })
        .fill(`A warm coat, described at a width of ${size.width} pixels.`);
      const saved = page.waitForResponse(
        (answer) =>
          answer.request().method() !== "GET" &&
          answer.url().includes("/api/merchant/products"),
      );
      await button(page, "Save product").click();
      await saved;
      await page.getByText("Saved", { exact: true }).first().waitFor();
      await page.getByRole("button", { name: /Version history/ }).click();
      await page
        .getByRole("button", { name: /View changes/ })
        .first()
        .click();
      const fields = page.locator(".history-comparison tbody th");
      await fields.first().waitFor();
      await inGerman(page);
      await fields.filter({ hasText: "Beschreibung" }).first().waitFor();
      assert.deepEqual(
        await brokenWords(fields),
        [],
        "The name of a field in the comparison is broken inside a word",
      );
    },
  },
  categories: {
    area: "productData",
    run: async (page) => {
      await part(page, "Categories");
      const arrow = await place(
        page
          .getByRole("treeitem")
          .first()
          .getByRole("button", { name: /subcategories/ })
          .locator("svg"),
      );
      assert.ok(
        arrow.width >= 14,
        `The arrow of a category is ${arrow.width}px wide`,
      );
    },
  },
  imports: {
    area: "imports",
    run: async (page) => {
      await page.getByRole("button", { name: "delivery.ndjson" }).click();
      for (const table of ["import-table", "import-errors"]) {
        await page.getByTestId(table).locator("tbody tr").first().waitFor();
        const columns = await page
          .getByTestId(table)
          .locator("tr")
          .evaluateAll((rows) =>
            rows.slice(0, 2).map((row) =>
              [...row.cells].map((cell) => {
                const range = document.createRange();
                range.selectNodeContents(cell);
                return cell.textContent.trim()
                  ? range.getBoundingClientRect().left
                  : null;
              }),
            ),
          );
        columns[0].forEach((left, i) => {
          if (left !== null && columns[1][i] !== null)
            assert.ok(
              Math.abs(left - columns[1][i]) <= 1.5,
              `${table}, column ${i + 1}: heading at ${left}, cell at ${columns[1][i]}`,
            );
        });
      }
    },
  },
  intake: {
    area: "assistant",
    run: async (page) => {
      await page.getByRole("button", { name: "Product or shop URL" }).click();
      const dialog = page.getByRole("dialog");
      await dialog.getByRole("button", { name: "Upload CSV" }).click();
      await dialog.locator("input[type=file]").setInputFiles({
        name: "delivery.csv",
        mimeType: "text/csv",
        buffer: Buffer.from("name,price,productNumber\nBrush,24.00,CARE-01\n"),
      });
      await dialog.getByText("delivery.csv").first().waitFor();
      // The browser writes the name into the field itself, so the field must still hold the file.
      const field = dialog.locator("input[type=file]");
      assert.equal((await place(field)).height > 20, true);
      assert.equal(
        await field.evaluate((e) => e.files[0]?.name),
        "delivery.csv",
        "The field for the file does not name the chosen file",
      );
    },
  },
  health: {
    area: "shopHealth",
    run: async (page, size) => {
      await page.locator(".shop-health-objectives").first().waitFor();
      if (size === SIZES.desk) {
        const beyond = await main(page)
          .locator(".vy-card .report-table")
          .evaluateAll((all) =>
            all.map(
              (table) =>
                table.getBoundingClientRect().right -
                table.closest(".vy-card").getBoundingClientRect().right,
            ),
          );
        assert.ok(beyond.length >= 2, "The tables of the shop health");
        assert.ok(
          Math.max(...beyond) <= -8,
          `A table of the shop health leaves its card: ${beyond}px`,
        );
      }
      for (const sentence of await page
        .locator(".shop-health-objectives")
        .all()) {
        const above = await sentence.evaluate(
          (e) =>
            e.getBoundingClientRect().top -
            e.previousElementSibling.getBoundingClientRect().bottom,
        );
        assert.ok(
          above >= 8,
          `A sentence of the shop health touches the figures above it: ${above}px`,
        );
      }
    },
  },
  channel: {
    area: "channels",
    run: async (page) => {
      await page
        .getByRole("article")
        .filter({ hasText: "Benelux" })
        .getByRole("button")
        .first()
        .click();
      await button(page, "Inherited settings").click();
      await button(page, "Currencies").click();
      const bar = page.locator(".settings-save-bar").first();
      await bar.waitFor();
      const words = await place(bar.locator(":scope > span").first()),
        save = await place(bar.locator("button").last());
      const look = await bar.evaluate((e) => {
        const c = getComputedStyle(e);
        return [c.display, c.position, c.borderTopStyle];
      });
      assert.deepEqual(
        look,
        ["flex", "sticky", "solid"],
        "The save bar of a channel has no look",
      );
      assert.ok(
        words.right <= save.left || words.bottom <= save.top,
        "The save bar lays its words below its button",
      );
    },
  },
  supply: {
    area: "channels",
    run: async (page, size) => {
      await page
        .getByRole("button", { name: /AI channels/ })
        .first()
        .click();
      const link = page.locator(".supply-link").first();
      const inputs = await places(link.locator("input"));
      if (size === SIZES.desk) shareLine("A supplier link", "top", inputs);
      shareLine("A supplier link", "height", inputs);
    },
  },
  flow: {
    area: "automation",
    run: async (page) => {
      await button(page, "Event flows").click();
      await page.getByRole("button", { name: /^Care after the order/ }).click();
      const drawing = page.locator(".flow-topology svg").first();
      await drawing.waitFor();
      const crossed = await drawing.evaluate((svg) => {
        const steps = [...svg.querySelectorAll('g[role="button"]')].map((g) => {
          const [x, y] = g
            .getAttribute("transform")
            .match(/[\d.]+/g)
            .map(Number);
          const r = g.querySelector("rect");
          return {
            x,
            y,
            right: x + Number(r.getAttribute("width")),
            bottom: y + Number(r.getAttribute("height")),
            name: g.getAttribute("aria-label"),
          };
        });
        const answers = [...svg.querySelectorAll("text[text-anchor]")]
          .map((text) => {
            const { x, y, width, height } = text.getBBox();
            const name = text.textContent;
            return { x, y, right: x + width, bottom: y + height, name };
          })
          .filter((answer) => /^(Yes|No)$/.test(answer.name));
        const found = [];
        for (const line of svg.querySelectorAll("path[marker-end]"))
          for (let at = 0, end = line.getTotalLength(); at <= end; at += 2) {
            const p = line.getPointAtLength(at);
            for (const s of [...steps, ...answers])
              if (
                p.x > s.x + 1 &&
                p.x < s.right - 1 &&
                p.y > s.y + 1 &&
                p.y < s.bottom - 1
              )
                found.push(s.name);
          }
        return {
          crossed: [...new Set(found)],
          steps: steps.length,
          answers: answers.length,
          lines: svg.querySelectorAll("path[marker-end]").length,
        };
      });
      assert.deepEqual(
        crossed,
        { crossed: [], steps: 4, answers: 2, lines: 4 },
        "A line of the flow crosses a step or an answer",
      );
    },
  },
  campaign: {
    area: "automation",
    run: async (page, size) => {
      await button(page, "Coupons & campaigns").click();
      await page.getByRole("button", { name: /^Winter weeks/ }).click();
      if (size === SIZES.desk)
        await fieldsShareLines("The time of a campaign", main(page), [
          "Starts at (local time)",
          "Ends at (local time)",
        ]);
    },
  },
  payment: {
    area: "commerce",
    more: "&settings=payment",
    run: async (page, size) => {
      await page.getByRole("button", { name: /^Invoice/ }).click();
      const [list, detail] = await places(
        page.locator(".intl-master-detail > *"),
      );
      if (size === SIZES.phone)
        apart("The list and the chosen payment method", list, detail, 0);
      else
        assert.ok(
          list.right <= detail.left,
          "The payment method stands beside its list",
        );
    },
  },
  email: {
    area: "apps",
    more: "&app=email",
    run: async (page, size) => {
      const options = page.locator(".email-notification-options label");
      await options.first().waitFor();
      if (size === SIZES.desk)
        await fieldsShareLines("The sender", page.locator(".email-panel"), [
          "Sender email",
          "Sender name",
        ]);
    },
  },
  team: {
    area: "users",
    run: async (page, size) => {
      // A wide desk shows whether both parts of the page end at the same width.
      if (size === SIZES.desk)
        await page.setViewportSize({ ...size, width: 1920 });
      const cards = page.locator(
        ".users-manager .commerce-card, .team-access .vy-card",
      );
      const members = await place(
        cards
          .filter({ has: page.getByRole("heading", { name: "Team members" }) })
          .last(),
      );
      const roles = await place(
        cards
          .filter({
            has: page.getByRole("heading", { name: "Roles", exact: true }),
          })
          .last(),
      );
      shareLine("The cards of the team", "width", [members, roles], 2);
      shareLine(
        "The actions of the members",
        "left",
        await places(page.locator(".member-row > button")),
      );
      shareLine(
        "The roles of the members",
        "left",
        await places(page.locator(".member-row > select")),
      );
    },
  },
  register: {
    area: "pos",
    run: async (page, size) => {
      await page.getByRole("button", { name: "Open register mode" }).click();
      await page
        .getByRole("button", { name: "Add product: Wool scarf" })
        .click();
      await page.getByText("Added to the sale: Wool scarf").waitFor();
      if (size === SIZES.phone)
        await page.getByRole("button", { name: /^Current sale/ }).click();
      await page.waitForTimeout(400);
      if (size === SIZES.desk) {
        const pay = page
          .locator(".pos-settlement")
          .getByRole("combobox")
          .first();
        await inSight("The payment method of the sale", pay);
        await inSight(
          "The end of the sale",
          page.getByRole("button", { name: "Complete sale" }),
        );
      }
      await page.getByText("1 item", { exact: false }).first().waitFor();
    },
  },
};

const browser = await chromium.launch();
const failed = [];
for (const [name, size] of Object.entries(SIZES)) {
  const context = await browser.newContext({
    locale: "en-GB",
    timezoneId: "Europe/Berlin",
    viewport: size,
    ignoreHTTPSErrors: true,
    reducedMotion: "reduce",
  });
  await context.addInitScript(() =>
    localStorage.setItem("rac-locale", "en-GB"),
  );
  const login = await context.newPage();
  await login.goto(`${fixture.base}/?shop=${fixture.shop}#merchant`);
  await login.getByRole("textbox", { name: "Email" }).fill(fixture.email);
  await login.locator('input[type="password"]').first().fill(fixture.password);
  await login.locator('input[type="password"]').first().press("Enter");
  await login.locator(".studio-signout").first().waitFor();
  await login.close();
  for (const [check, { area, more = "", run }] of Object.entries(checks)) {
    if (only.length && !only.includes(check)) continue;
    const page = await context.newPage();
    page.setDefaultTimeout(15_000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(String(error)));
    try {
      await page.goto(
        `${fixture.base}/?shop=${fixture.shop}&studio=${area}${more}#merchant`,
      );
      await page.locator(".studio-signout").first().waitFor();
      await page.evaluate(() => document.fonts.ready);
      await run(page, size);
      await boxesBesideLabels("The screen", main(page));
      const wide = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      );
      assert.ok(wide <= 0, `The page scrolls sideways by ${wide}px`);
      assert.deepEqual(errors, []);
      console.log(`ok ${check} at ${name} width`);
    } catch (error) {
      failed.push(`${check} at ${name} width`);
      console.error(`FAILED ${check} at ${name} width: ${error.message}`);
    }
    await page
      .screenshot({
        path: path.join(process.env.LAYOUT_ARTIFACTS, `${check}-${name}.png`),
      })
      .catch(() => {});
    await page.close();
  }
  await context.close();
}
await browser.close();
assert.deepEqual(failed, []);
