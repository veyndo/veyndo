/** What canvas controls share inside the designer: the command designer, the viewport breakpoint, preview data and the agent entry. */
import { createContext, useContext } from "react";
import type { Breakpoint, Page } from "../model";
import type { SiteProduct } from "../Renderer";
import type { Designer } from "./useDesigner";
import type { ShopperFinding, ShopperRun } from "./shopper-findings";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { OfferCommitmentLineInput } from "./section-library";

export type CanvasControls = {
  d: Designer;
  breakpoint: Breakpoint;
  products: SiteProduct[];
  pages: Page[];
  writable: boolean;
  /** Opens the agent rail for the current selection. */
  onAgent: () => void;
  /** Speaks a short result to screen readers. */
  announce: (text: string) => void;
  request: RequestFn;
  /** Opens another page (for example a reusable section) in the designer. */
  openPage: (page: Page) => void;
  /** Timeline preview: one section pinned to a scroll progress (0–100) while scrubbing. */
  scrub: { id: string; value: number } | null;
  setScrub: (scrub: { id: string; value: number } | null) => void;
  /** True in a sandbox (prepare tests); false on the live shop (start and read them out). */
  sandbox: boolean;
  /** Optional backend-compiled `offerPlan.lines` attached to the active model page so the palette inserts real parts without guessing. */
  offerPlanLines?: OfferCommitmentLineInput[];
  /** The last shopper check of the draft and the findings it yields for the page as it is now. */
  shopper: {
    run: ShopperRun | null;
    setRun: (run: ShopperRun | null) => void;
    findings: ShopperFinding[];
    counts: Record<string, number>;
  };
};
export const CanvasContext = createContext<CanvasControls | null>(null);
export const useCanvas = () => useContext(CanvasContext);
/** The viewport breakpoint a device preview edits. */
export const breakpointOf = (
  device: "desktop" | "tablet" | "mobile",
): Breakpoint => (device === "desktop" ? "base" : device);
