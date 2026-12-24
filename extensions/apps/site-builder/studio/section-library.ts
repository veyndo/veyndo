/** Ready-made sections composed from ordinary block kinds and style tokens; inserting one is a list of typed commands. */
import { newBlock, type Block } from "../model";
import { newSectionId, type Command } from "../commands";
import type { WysiwygWord } from "./wysiwyg-i18n";
import type { OfferPlanLineRef } from "../../../../frontend/src/shared/commerce/activeOfferPlan";

export type Preset = "testimonial" | "split" | "banner" | "featured";
export const presets: { id: Preset; hint: WysiwygWord; kind: Block["kind"] }[] =
  [
    { id: "testimonial", hint: "testimonialHint", kind: "text" },
    { id: "split", hint: "splitHint", kind: "image" },
    { id: "banner", hint: "bannerHint", kind: "text" },
    { id: "featured", hint: "featuredHint", kind: "products" },
  ];
const fresh = (block: Block): Block => ({ ...block, id: newSectionId() });

/** The sections of a preset in the main content language, labelled in the editor's interface language. */
export function presetBlocks(
  preset: Preset,
  mainLocale: string,
  word: (key: WysiwygWord) => string,
): Block[] {
  switch (preset) {
    case "testimonial":
      return [
        fresh({
          ...newBlock("text", mainLocale, word("testimonialQuote")),
          style: { base: { tone: "muted", align: "center", padding: 72 } },
        }),
      ];
    case "split":
      return [
        fresh({
          ...newBlock("image", mainLocale, word("split")),
          style: { base: { width: "half" } },
        }),
        fresh({
          ...newBlock("text", mainLocale, word("split")),
          style: { base: { width: "half", padding: 56 } },
        }),
      ];
    case "banner":
      return [
        fresh({
          ...newBlock("text", mainLocale, word("banner")),
          style: { base: { tone: "accent", align: "center", padding: 40 } },
        }),
      ];
    case "featured":
      return [
        fresh({
          ...newBlock("products", mainLocale, word("featured")),
          style: { base: { columns: 4 }, mobile: { columns: 2 } },
        }),
      ];
  }
}
/** Commands that insert a preset's sections at a position. */
export const presetCommands = (blocks: Block[], at: number): Command[] =>
  blocks.map((block, i) => ({ op: "insertSection", at: at + i, block }));

/** A published offer line as `extractActiveOfferPlanLines` reads it. */
export type OfferCommitmentLineInput = OfferPlanLineRef;

/** The part that shows what a commitment gives the buyer, besides the offer itself; null when the offer alone does. */
const commitmentParts: Record<string, string | null> = {
  deliver: null,
  loan_and_return: "capacity-slot",
  reserve_window: "capacity-slot",
  grant_access: "entitlement-list",
  meter_usage: "usage-meter",
  provide_service: null,
  split_settlement: null,
  quote_agreement: null,
};

/** Commitments no section can show yet; the palette names them instead of placing something that would mislead. */
export const unsupportedCommitments = (lines: OfferCommitmentLineInput[]) => [
  ...new Set(
    lines.map((line) => line.commitment).filter((c) => !(c in commitmentParts)),
  ),
];

/** The configuration of a section when the published offers leave exactly one possibility; else the merchant chooses. */
export function onlyOfferConfig(
  part: string,
  lines: OfferCommitmentLineInput[],
  mainLocale: string,
): Record<string, unknown> | undefined {
  const fitting = offerPlanBlocks(lines, mainLocale).filter(
    (block) => block.part?.id === part,
  );
  return fitting.length === 1 ? fitting[0].part?.config : undefined;
}

/**
 * The sections of published offers: every offer once as a whole, because checkout refuses single lines of
 * a composed one, and what its lines let the buyer book, use or consume. Each configuration is complete.
 */
export function offerPlanBlocks(
  lines: OfferCommitmentLineInput[],
  mainLocale: string,
): Block[] {
  const seen = new Set<string>();
  const out: Block[] = [];
  const push = (
    id: string,
    config: Record<string, string>,
    /** Two lines on one pool share one time picker. */
    identity: unknown = config,
  ) => {
    const key = JSON.stringify([id, identity]);
    if (seen.has(key)) return;
    seen.add(key);
    out.push(
      fresh({
        ...newBlock("part", mainLocale, ""),
        // Every part shows its own heading in the shopper's language.
        text: {},
        part: { id, version: 1, config },
      }),
    );
  };
  for (const line of lines) {
    const part = commitmentParts[line.commitment];
    if (part === undefined) continue;
    const { modelId, modelLineId: lineId } = line;
    if (part === "capacity-slot")
      push(part, { modelId, lineId }, [modelId, line.resourceKey ?? ""]);
    else if (part === "usage-meter") push(part, { modelId });
    else if (part) push(part, {});
    push("offer-bundle", { modelId });
  }
  return out;
}
