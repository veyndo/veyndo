/** App view documents bind the read the host ran: translated rows in the language chain, and the frame for an empty page. */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  appDocumentData,
  fittingDocument,
  type Definition,
} from "../../src/shared/apps/ConversationAppViews";
import { validateDocument } from "../../src/kit/catalog";

// The bundled Product Guide's package contract declares documents for its shopper view (tests run from frontend/).
const contract = JSON.parse(
  readFileSync(
    "../extensions/apps/assistant-examples/mcp-app.contract.json",
    "utf8",
  ),
);
const shopper = { document: contract.views.shopper };
const definition = (chain: string[]): Definition => ({
  label: { en: "Product guide" },
  view: {},
  toolName: "app.example_agent_results.list_entries",
  localeChain: chain,
  document: shopper.document[chain[1]] ?? shopper.document.en,
  translatable: ["title", "body"],
});
const result = {
  elements: [
    {
      id: "a",
      revision: 1,
      product_id: "chair",
      title: { en: "Oil the oak", de: "Eiche ölen" },
      body: { en: "Twice a year.", de: "Zweimal im Jahr." },
      segment: "standard",
    },
  ],
  hasMore: false,
};

describe("app view documents", () => {
  it("resolve translatable fields along the language chain", () => {
    const data = appDocumentData(
      definition(["de-DE", "de", "en-GB", "en"]),
      { limit: 3 },
      result,
    );
    expect(data.rows[0]).toMatchObject({
      title: "Eiche ölen",
      body: "Zweimal im Jahr.",
      segment: "standard",
    });
    // The main language fills in where the reader's language is missing.
    const french = appDocumentData(
      definition(["fr-FR", "fr", "en-GB", "en"]),
      {},
      result,
    );
    expect(french.rows[0]).toMatchObject({ title: "Oil the oak" });
    expect(data.result).toBe(result);
  });

  it("render in place when the read returned rows", () => {
    const german = definition(["de-DE", "de", "en-GB", "en"]);
    const admission = fittingDocument(german, {}, result, "de-DE");
    expect(admission).toBeDefined();
    // The bundled document renders without a single refusal for an ordinary result.
    const check = validateDocument(german.document, admission!);
    expect(check.ok && check.problems).toEqual([]);
    // An empty page leaves the framed view and its empty state in charge.
    expect(fittingDocument(german, {}, { elements: [] }, "de-DE")).toBe(
      undefined,
    );
    expect(
      fittingDocument({ ...german, document: undefined }, {}, result, "de-DE"),
    ).toBe(undefined);
  });
});
