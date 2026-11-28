/** What canvas controls share inside the designer: the command designer, the viewport breakpoint, preview data and the agent entry. */
import { createContext, useContext } from "react";
import type { Breakpoint, Page } from "../model";
import type { SiteProduct } from "../Renderer";
import type { Designer } from "./useDesigner";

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
};
export const CanvasContext = createContext<CanvasControls | null>(null);
export const useCanvas = () => useContext(CanvasContext);
/** The viewport breakpoint a device preview edits. */
export const breakpointOf = (
  device: "desktop" | "tablet" | "mobile",
): Breakpoint => (device === "desktop" ? "base" : device);
