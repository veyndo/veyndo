/** Site-builder parts: the committed server schema matches the kit contracts; placed parts resolve live products. */
import { readFileSync, writeFileSync } from "node:fs";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  SitePart,
  blockWord,
  newPartRef,
  partProducts,
  serverSchemas,
  sitePart,
} from "../../../extensions/apps/site-builder/site-parts";
import { newBlock } from "../../../extensions/apps/site-builder/model";
import {
  offerPlanBlocks,
  onlyOfferConfig,
  unsupportedCommitments,
} from "../../../extensions/apps/site-builder/studio/section-library";
import { selectedProducts } from "../../../extensions/apps/site-builder/usePageProducts";

// Tests run from frontend/.
const file = "../extensions/apps/site-builder/part-schemas.json";
const generated = `${JSON.stringify(serverSchemas(), null, 2)}\n`;

describe("server part schemas", () => {
  it("match the kit contracts (WRITE_PART_SCHEMAS=1 regenerates)", () => {
    if (process.env.WRITE_PART_SCHEMAS) writeFileSync(file, generated);
    // Compared as data: Prettier owns the file layout.
    expect(JSON.parse(readFileSync(file, "utf8"))).toEqual(serverSchemas());
  });
});

const product = {
  id: "bag",
  name: "Everyday bag",
  price: 169,
  currency: "EUR",
  stock: 4,
  media: [],
};
const block = (id: string, config: Record<string, unknown>) => ({
  ...newBlock("part", "en-GB", "Part"),
  part: { ...newPartRef(sitePart(id)!), config },
});

describe("placed parts", () => {
  it("start from contract defaults and expose their products", () => {
    expect(newPartRef(sitePart("product-card")!)).toEqual({
      id: "product-card",
      version: 1,
      config: {},
    });
    const b = block("product-card", { productId: "bag" });
    expect(partProducts(b)).toEqual(["bag"]);
    expect(
      selectedProducts({
        content: {
          blocks: [
            b,
            { ...newBlock("products", "en-GB", "P"), products: ["shoe"] },
          ],
        },
      } as never),
    ).toEqual(["bag", "shoe"]);
  });

  it("render with live product data and pass the quantity to the host", () => {
    const onAdd = vi.fn();
    const { rerender, container } = render(
      <SitePart
        block={block("product-summary", { productId: "bag" })}
        products={[product]}
        language="en-GB"
        onAdd={onAdd}
      />,
    );
    fireEvent.change(screen.getByRole("spinbutton"), {
      target: { value: "3" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    expect(onAdd).toHaveBeenCalledWith("bag", 3);
    rerender(
      <SitePart
        block={block("product-card", { productId: "gone" })}
        products={[product]}
        language="en-GB"
      />,
    );
    expect(container).toBeEmptyDOMElement();
    rerender(
      <SitePart
        block={block("product-card", { productId: 7 })}
        products={[product]}
        language="en-GB"
      />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("start complete when the published offers leave one possibility and open otherwise", () => {
    const lines = [offerLine("fleet", "truck", "reserve_window", "truck-pool")];
    const config = (part: string, all = lines) =>
      newPartRef(sitePart(part)!, onlyOfferConfig(part, all, "en-GB")).config;
    expect(config("offer-bundle")).toEqual({ modelId: "fleet" });
    expect(config("capacity-slot")).toEqual({
      modelId: "fleet",
      lineId: "truck",
    });
    // Two offers are a choice of the merchant, never the first one of a list.
    const two = [...lines, offerLine("energy", "meter", "meter_usage")];
    expect(config("offer-bundle", two)).toEqual({});
    expect(config("usage-meter", two)).toEqual({ modelId: "energy" });
    expect(config("offer-bundle", [])).toEqual({});
  });
});

const offerLine = (
  modelId: string,
  modelLineId: string,
  commitment: string,
  resourceKey?: string,
) => ({
  lineId: `${modelId}@1.0.0:${modelLineId}`,
  commitment,
  ...(resourceKey ? { resourceKey } : {}),
  modelId,
  modelLineId,
});
const configs = (lines: ReturnType<typeof offerLine>[]) =>
  offerPlanBlocks(lines, "en-GB").map((b) => [b.part!.id, b.part!.config]);

/** The sections the palette writes for one published line per commitment; `scripts/site_commands.py` saves exactly these on the real server. */
const sectionsFile =
  "../extensions/apps/site-builder/tests/offer-sections.json";
type SectionCase = {
  modelId: string;
  lineId: string;
  commitment: string;
  sections?: unknown[];
};

describe("sections of published offers", () => {
  it("match what the server suite saves for every commitment (WRITE_PART_SCHEMAS=1 regenerates)", () => {
    const cases = JSON.parse(
      readFileSync(sectionsFile, "utf8"),
    ) as SectionCase[];
    const written = cases.map(({ modelId, lineId, commitment }) => ({
      modelId,
      lineId,
      commitment,
      sections: offerPlanBlocks(
        [offerLine(modelId, lineId, commitment)],
        "en-GB",
      ).map((b) => b.part),
    }));
    if (process.env.WRITE_PART_SCHEMAS)
      writeFileSync(sectionsFile, `${JSON.stringify(written, null, 2)}\n`);
    else expect(cases).toEqual(written);
  });

  it("are complete for every commitment, so that the page contract accepts them", () => {
    const expected: Record<string, string[]> = {
      deliver: ["offer-bundle"],
      provide_service: ["offer-bundle"],
      split_settlement: ["offer-bundle"],
      quote_agreement: ["offer-bundle"],
      grant_access: ["entitlement-list", "offer-bundle"],
      meter_usage: ["usage-meter", "offer-bundle"],
      reserve_window: ["capacity-slot", "offer-bundle"],
      loan_and_return: ["capacity-slot", "offer-bundle"],
    };
    for (const [commitment, partIds] of Object.entries(expected)) {
      // Neither a missing pool nor a missing product may leave a section without its reference.
      const blocks = offerPlanBlocks(
        [offerLine("fleet", "line", commitment)],
        "en-GB",
      );
      expect(blocks.map((b) => b.part!.id)).toEqual(partIds);
      for (const { part } of blocks) {
        const parsed = sitePart(part!.id)!.parseConfig(part!.config);
        expect(parsed, `${commitment}: ${part!.id}`).toEqual({
          ok: true,
          config: part!.config,
        });
      }
    }
  });

  it("carry no heading of their own and are listed by the name of their part", () => {
    const [picker] = offerPlanBlocks(
      [offerLine("fleet", "truck", "reserve_window", "a")],
      "en-GB",
    );
    expect(picker.text).toEqual({});
    expect(blockWord(picker)).toBe("partCapacitySlot");
    expect(blockWord(newBlock("text", "en-GB", "Text"))).toBe("text");
  });

  it("place each offer once as a whole and one time picker per pool", () => {
    expect(
      configs([
        offerLine("fleet", "truck", "reserve_window", "a"),
        offerLine("fleet", "trailer", "loan_and_return", "b"),
        offerLine("fleet", "spare", "reserve_window", "a"),
        offerLine("energy", "meter", "meter_usage"),
      ]),
    ).toEqual([
      ["capacity-slot", { modelId: "fleet", lineId: "truck" }],
      ["offer-bundle", { modelId: "fleet" }],
      ["capacity-slot", { modelId: "fleet", lineId: "trailer" }],
      ["usage-meter", { modelId: "energy" }],
      ["offer-bundle", { modelId: "energy" }],
    ]);
  });

  it("name a commitment without a section instead of placing a misleading one", () => {
    const lines = [
      offerLine("fleet", "truck", "deliver"),
      offerLine("carbon", "credit", "offset_emissions"),
    ];
    expect(configs(lines)).toEqual([["offer-bundle", { modelId: "fleet" }]]);
    expect(unsupportedCommitments(lines)).toEqual(["offset_emissions"]);
  });

  it("refuse a configuration that names nothing to sell or book", () => {
    const ok = (id: string, config: object) =>
      sitePart(id)!.parseConfig(config).ok;
    expect(ok("offer-bundle", {})).toBe(false);
    expect(ok("offer-bundle", { productId: "bag" })).toBe(true);
    expect(ok("capacity-slot", { modelId: "fleet" })).toBe(false);
    expect(ok("capacity-slot", { resourceKey: "pool" })).toBe(true);
    expect(ok("usage-meter", { periodKey: "" })).toBe(false);
    expect(ok("usage-meter", {})).toBe(true);
  });
});
