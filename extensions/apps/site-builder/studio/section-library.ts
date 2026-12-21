/** Ready-made sections composed from ordinary block kinds and style tokens; inserting one is a list of typed commands. */
import { newBlock, type Block } from "../model";
import { newSectionId, type Command } from "../commands";
import type { WysiwygWord } from "./wysiwyg-i18n";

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

export type OfferCommitmentLineInput = {
  lineId: string;
  commitment: string;
  resourceKey?: string;
};

/** Derives structured Experience Designer part blocks directly from backend-compiled `offerPlan.lines` without hardcoded profile names. */
export function offerPlanBlocks(
  lines: OfferCommitmentLineInput[],
  mainLocale: string,
): Block[] {
  const seen = new Set<string>();
  const out: Block[] = [];
  const pushPart = (
    partId: string,
    label: string,
    config: Record<string, unknown> = {},
  ) => {
    const key = JSON.stringify([partId, config]);
    if (seen.has(key)) return;
    seen.add(key);
    out.push(
      fresh({
        ...newBlock("part", mainLocale, label),
        part: { id: partId, version: 1, config },
      }),
    );
  };
  for (const line of lines) {
    if (line.commitment === "deliver") {
      pushPart("offer-bundle", line.lineId);
    } else if (
      line.commitment === "loan_and_return" ||
      line.commitment === "reserve_window"
    ) {
      pushPart(
        "capacity-slot",
        line.lineId,
        line.resourceKey ? { resourceKey: line.resourceKey } : {},
      );
      pushPart("offer-bundle", line.lineId);
    } else if (line.commitment === "grant_access") {
      pushPart("entitlement-list", line.lineId);
    } else if (line.commitment === "meter_usage") {
      pushPart("usage-meter", line.lineId);
    } else {
      pushPart("offer-bundle", line.lineId);
    }
  }
  return out;
}
