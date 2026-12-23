/** Two versions of a record are compared in the words of the interface: every value once, nothing internal, in all four languages. */
import { render, renderHook, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { ContentLanguage } from "../../src/shared/i18n/ContentLanguage";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import EntityHistory from "../../src/shared/history/EntityHistory";
import { fieldChanges } from "../../src/shared/history/history-fields";
import { useHistoryText } from "../../src/shared/history/history-i18n";

const product = {
  record: {
    id: "scarf",
    revision: 4,
    content_revision: 1,
    price: 169,
    price_decimal: 169,
    description: "A soft wool scarf.",
    updated_at: "2026-12-01T09:00:00Z",
    extra: { shippingFree: null, seo: {}, optionValues: null },
    media: [{ id: "one", alt: null }],
  },
  translations: { "en-GB": { name: null, description: "A soft wool scarf." } },
};
const changed = {
  record: {
    ...product.record,
    revision: 5,
    content_revision: 2,
    price: 1249.5,
    price_decimal: 1249.5,
    description: "Scarf, gray.",
    updated_at: "2026-12-02T09:00:00Z",
    extra: {
      shippingFree: true,
      seo: { en: { title: "Wool scarf" } },
      optionValues: { fit: { slim: { en: "Slim" } } },
    },
    media: [
      { id: "one", alt: { en: "Front" } },
      { id: "two", alt: { en: "Back" } },
    ],
  },
  translations: { "en-GB": { name: null, description: "Scarf, gray." } },
};
const names = (locale: "en-GB" | "de-DE" | "es-ES" | "fr-FR") =>
  renderHook(() => useHistoryText(), {
    wrapper: ({ children }) => (
      <LocaleScope locale={locale}>{children}</LocaleScope>
    ),
  }).result.current.names;

it("lists every changed value once and in words", async () => {
  const request = vi.fn(async (path: string) =>
    path.endsWith("/7")
      ? { id: 7, before: product, after: changed }
      : {
          elements: [
            {
              id: 7,
              revision: 5,
              actor: "customer:buyer@example.test",
              source: "staging.clone",
              reason: null,
              createdAt: "2026-12-02T09:00:00Z",
              hasPrevious: true,
            },
          ],
          nextCursor: null,
          canRestore: false,
        },
  );
  render(
    <LocaleScope locale="en-GB">
      <ContentLanguage
        locales={["en", "de"]}
        regions={["en-GB", "de-DE"]}
        mainLocale="en"
      >
        <EntityHistory request={request} entity="product" id="scarf" />
      </ContentLanguage>
    </LocaleScope>,
  );
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: /Version history/ }));
  const entry = await screen.findByRole("button", { name: /v5/ });
  expect(entry).toHaveTextContent("buyer@example.test");
  expect(entry).toHaveTextContent("Test environment");
  await user.click(entry);
  const rows = within(await screen.findByRole("table"))
    .getAllByRole("row")
    .slice(1)
    .map((row) => [...row.children].map((cell) => cell.textContent));
  expect(rows).toEqual([
    ["Price", "169", "1,249.5"],
    ["Description · British English", "A soft wool scarf.", "Scarf, gray."],
    ["Free shipping", "—", "Yes"],
    ["Search engines · Meta title · British English", "—", "Wool scarf"],
    ["Names of the options · fit · slim · British English", "—", "Slim"],
    ["Media item 1 · Alternative text · British English", "—", "Front"],
    ["Media item 2 · Alternative text · British English", "—", "Back"],
  ]);
});

it("words the comparison in every language of the interface", () => {
  const labels = (locale: "de-DE" | "es-ES" | "fr-FR") =>
    fieldChanges(product, changed, names(locale)).map((c) => c.label);
  expect(labels("de-DE").slice(0, 3)).toEqual([
    "Preis",
    expect.stringMatching(/^Beschreibung · .*Englisch/),
    "Versandkostenfrei",
  ]);
  expect(labels("es-ES")[2]).toBe("Envío gratis");
  expect(labels("fr-FR")[2]).toBe("Livraison gratuite");
});

it("tells an identifier from a language and names states, regions and what a channel sets for itself", () => {
  const n = names("en-GB");
  expect(
    fieldChanges(
      { state: "in_progress", payment: { id: "a" }, name: { id: "Kursi" } },
      { state: "completed", payment: { id: "b" }, name: { id: "Meja" } },
      n,
    ),
  ).toEqual([
    { label: "State", before: "In progress", after: "Completed" },
    { label: "Name · Indonesian", before: "Kursi", after: "Meja" },
  ]);
  expect(
    fieldChanges(
      { data: { taxes: [{ id: "full", rates: { BE: 20 } }] } },
      { data: { taxes: [{ id: "full", rates: { BE: 21 } }] } },
      n,
    ),
  ).toEqual([
    { label: "Tax class · Tax rate · Belgium", before: "20", after: "21" },
  ]);
  expect(
    fieldChanges(
      { data: [{ path: ["payments", "card", "active"], value: true }] },
      {
        data: [
          { path: ["payments", "card", "active"], value: false },
          { path: ["payments", "card", "name", "de"], value: "Karte" },
        ],
      },
      n,
    ),
  ).toEqual([
    { label: "Payment methods · Card · Active", before: "Yes", after: "No" },
    {
      label: "Payment methods · Card · Name · German",
      before: "—",
      after: "Karte",
    },
  ]);
});

it("says so when a version changed only internal values", () => {
  expect(
    fieldChanges(
      { data: {}, cache_version: "a", revision: 1 },
      { data: {}, cache_version: "b", revision: 2 },
      names("en-GB"),
    ),
  ).toEqual([]);
});

it("shows formatted text as the words it contains", () => {
  const text = (...lines: string[]) => ({
    description: {
      en: [
        {
          id: "block",
          doc: {
            type: "doc",
            content: lines.map((line) => ({
              type: "paragraph",
              content: [{ type: "text", text: line }],
            })),
          },
        },
      ],
    },
  });
  expect(
    fieldChanges(
      text("Soft wool."),
      text("Soft wool.", "Made in Porto."),
      names("en-GB"),
    ),
  ).toEqual([
    {
      label: "Description · English",
      before: "Soft wool.",
      after: "Soft wool.\nMade in Porto.",
    },
  ]);
});
