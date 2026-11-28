/** Maps bounded section style tokens per breakpoint to renderer-owned CSS variables and attributes; no merchant CSS is ever emitted. */
import type { CSSProperties } from "react";
import type { Block, Breakpoint, SectionStyle, SiteLink } from "./model";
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
      layoutStyle[`--span-${k}`] = s.width === "half" ? "span 1" : "1 / -1";
      layout["data-width"] = "";
    }
    if (s.hidden) layout[`data-hidden-${k}`] = "true";
  }
  return { style, attrs, layout, layoutStyle };
}

/** The address a section button opens; product links open through the shop's product route. */
export function linkHref(link: SiteLink): string {
  switch (link.kind) {
    case "page":
      return `#page/${encodeURIComponent(link.target)}`;
    case "category":
      // The storefront's collection view lists the channel's categories.
      return "#collection";
    case "url":
      return link.target;
    case "product":
      return `#product/${encodeURIComponent(link.target)}`;
  }
}
