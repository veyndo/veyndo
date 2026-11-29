/** Maps bounded section style tokens per breakpoint to renderer-owned CSS variables and attributes; no merchant CSS is ever emitted. */
import type { CSSProperties } from "react";
import type { Block, Breakpoint, Cell, SectionStyle, SiteLink } from "./model";
import { effectiveStyle } from "./commands";

const suffix: Record<Breakpoint, string> = {
  base: "b",
  tablet: "t",
  mobile: "m",
};
const tone = {
  default: ["transparent", "inherit"],
  muted: ["var(--site-tone-muted)", "inherit"],
  accent: ["var(--site-accent)", "var(--site-accent-text)"],
  inverted: ["var(--site-foreground)", "var(--site-background)"],
} as const;
const margin = { start: "0", center: "auto", end: "auto 0 auto auto" } as const;
/** Spans in the page's six-column grid. */
const span = {
  full: "1 / -1",
  half: "span 3",
  third: "span 2",
  "two-thirds": "span 4",
} as const;
const ratio = {
  auto: "auto",
  square: "1 / 1",
  portrait: "4 / 5",
  landscape: "4 / 3",
  wide: "16 / 9",
} as const;

/** The style of one breakpoint as the renderer uses it: base and tablet inherit, mobile keeps responsive defaults for columns and width. */
function resolved(block: Block, breakpoint: Breakpoint): SectionStyle {
  const style = effectiveStyle(block, breakpoint);
  if (breakpoint === "mobile")
    return {
      ...style,
      columns: block.style?.mobile?.columns,
      width: block.style?.mobile?.width,
    };
  return style;
}

/** CSS variables and data attributes for a section; the wrapper (Studio) or the section (shop) is the grid item. */
export function sectionStyle(block: Block): {
  style: CSSProperties;
  attrs: Record<string, string>;
  layout: Record<string, string>;
  layoutStyle: CSSProperties;
} {
  const style: Record<string, string> = {},
    attrs: Record<string, string> = {},
    layout: Record<string, string> = {},
    layoutStyle: Record<string, string> = {};
  if (!block.style) return { style, attrs, layout, layoutStyle };
  const motion = block.style.base?.motion;
  if (motion && motion !== "none") attrs["data-vy-motion"] = motion;
  for (const breakpoint of ["base", "tablet", "mobile"] as Breakpoint[]) {
    const s = resolved(block, breakpoint),
      k = suffix[breakpoint];
    if (s.padding !== undefined) {
      style[`--pad-${k}`] = `${s.padding}px`;
      attrs["data-pad"] = "";
    }
    if (s.align) {
      style[`--al-${k}`] = s.align;
      style[`--mi-${k}`] = margin[s.align];
      attrs["data-align"] = "";
    }
    if (s.columns) {
      style[`--cols-${k}`] = String(s.columns);
      attrs["data-cols"] = "";
    }
    if (s.tone) {
      style[`--bg-${k}`] = tone[s.tone][0];
      style[`--fg-${k}`] = tone[s.tone][1];
      attrs["data-tone"] = "";
    }
    if (s.width) {
      layoutStyle[`--span-${k}`] = span[s.width];
      layout["data-width"] = "";
    }
    if (s.ratio || s.focalX !== undefined || s.focalY !== undefined) {
      style[`--ratio-${k}`] = ratio[s.ratio ?? "auto"];
      style[`--fx-${k}`] = `${s.focalX ?? 50}%`;
      style[`--fy-${k}`] = `${s.focalY ?? 50}%`;
      attrs["data-crop"] = "";
    }
    if (s.hidden) layout[`data-hidden-${k}`] = "true";
    // The scroll timeline of this viewport; the scene runtime reads the one matching the page width.
    if (s.scroll) {
      attrs["data-cine"] = "";
      attrs[`data-cine-scroll-${k}`] = JSON.stringify(s.scroll);
    }
  }
  return { style, attrs, layout, layoutStyle };
}

/** The address a section button opens; product links open through the shop's product route. */
export function linkHref(link: SiteLink): string {
  switch (link.kind) {
    case "page":
      return `#page/${encodeURIComponent(link.target)}`;
    case "category":
      // The native listing filtered to this category (`all` lists everything).
      return `#collection/${encodeURIComponent(link.target)}`;
    case "url":
      return link.target;
    case "product":
      return `#product/${encodeURIComponent(link.target)}`;
  }
}

/** A column's span of the six-column grid per viewport; columns share the width equally unless set, and stack on mobile. */
export function cellStyle(cell: Cell, count: number): CSSProperties {
  const equal = String(Math.max(1, Math.round(6 / Math.max(1, count))));
  const base = String(cell.span?.base ?? equal);
  const tablet = String(cell.span?.tablet ?? cell.span?.base ?? equal);
  const mobile = String(cell.span?.mobile ?? 6);
  return {
    "--cs-b": base,
    "--cs-t": tablet,
    "--cs-m": mobile,
  } as CSSProperties;
}
