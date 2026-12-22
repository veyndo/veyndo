/** Binds a Glass proposal to one section of the open draft; a section the page does not have becomes a visible choice, never a silent whole-page request. */
import { useEffect, useRef, useState } from "react";
import { flatten, locate } from "../commands";
import { effectivePages, type BlockKind, type Page } from "../model";
import type { DesignProposalInput } from "./ShopDesigner";
import type { Designer } from "./useDesigner";

export type GlassProposal = DesignProposalInput & {
  /** `section`: the selected section. `choose`: nothing matched, the merchant decides. `page`: the whole page, chosen by the merchant. */
  target: "section" | "choose" | "page";
  /** The generated page was replaced after the proposal was written. */
  stale: boolean;
};

/** Regions of the generated page that name a section kind differently. */
const regionKinds: Record<string, BlockKind> = {
  headline: "hero",
  brandHero: "hero",
};

/** The top-level section a proposal means: its named section, a section with the region's ID, or the only section of that kind. */
export function proposalSection(
  page: Page,
  { region, block }: Pick<DesignProposalInput, "region" | "block">,
): string | undefined {
  const top = (id: string) => {
    const found = locate(page, id);
    return found && (found.parent?.section ?? found.block.id);
  };
  if (block) return top(block);
  const kind = regionKinds[region] ?? region;
  const named = flatten(page).filter((row) => row.block.kind === kind);
  return top(region) ?? (named.length === 1 ? top(named[0].block.id) : "");
}

export default function useGlassProposal({
  incoming,
  ready,
  d,
  nativeHome,
  onOpen,
  onShow,
  onConsumed,
}: {
  incoming?: DesignProposalInput;
  /** The private draft can be edited; before that the proposal stays with its owner. */
  ready: boolean;
  d: Designer;
  /** The unsaved home page of a shop that has none yet, once its preview is known. */
  nativeHome: () => Page | undefined;
  onOpen: (page: Page) => void;
  onShow: () => void;
  onConsumed?: () => void;
}) {
  const [proposal, setProposal] = useState<GlassProposal>();
  const key = incoming ? JSON.stringify(incoming) : "";
  const bound = useRef("");
  const pages = effectivePages(d.workingPages, d.channel).filter(
    (page) => page.status !== "archived",
  );
  const native = !d.draft && !pages.some((page) => page.slug === "home");
  const unsavedHome = native && ready && incoming ? nativeHome() : undefined;
  useEffect(() => {
    if (!incoming) bound.current = "";
    if (!incoming || !ready || !d.loaded || bound.current === key) return;
    if (!d.draft) {
      // A saved home page opens on its own; only a shop without one starts from its native home.
      if (unsavedHome) onOpen(unsavedHome);
      return;
    }
    const named = incoming.page
      ? pages.find(
          (page) => page.id === incoming.page || page.slug === incoming.page,
        )
      : d.draft;
    if (named && named.id !== d.draft.id) {
      onOpen(named);
      return;
    }
    bound.current = key;
    const section = named && proposalSection(named, incoming);
    d.setSelected(section || "");
    setProposal({
      ...incoming,
      target: section ? "section" : "choose",
      stale: false,
    });
    void incoming
      .isCurrent?.()
      .then((current) => {
        if (!current && bound.current === key)
          setProposal((p) => p && { ...p, stale: true });
      })
      .catch(() => {});
    onShow();
    onConsumed?.();
  }, [key, ready, d.loaded, d.channel, d.draft?.id, !!unsavedHome]);
  const picked = !!d.selected && !d.selected.startsWith("chrome.");
  useEffect(() => {
    if (proposal?.target === "choose" && picked)
      setProposal({ ...proposal, target: "section" });
  }, [proposal, picked]);
  return {
    proposal,
    useWholePage: () => {
      d.setSelected("");
      setProposal((p) => p && { ...p, target: "page" });
    },
    dismiss: () => setProposal(undefined),
  };
}
