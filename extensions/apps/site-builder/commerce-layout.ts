/** Native commerce sections share the channel page document and its existing publication boundary. The product page, the category page and every surface of the published business is one such document. */
import { effectivePages, type Page } from "./model";
import layouts from "./commerce-layouts.json";

/** The built-in controls of each page, which the server requires exactly once. */
export const commerceSections = layouts;
export type CommerceLayout = keyof typeof layouts;
export const commerceLayouts = Object.keys(layouts) as CommerceLayout[];
export const commerceSlug = (kind: CommerceLayout) => `layout-${kind}`;

export function layoutKind(page?: Page): CommerceLayout | undefined {
  if (!page?.content.blocks.some((block) => block.kind === "native")) return;
  return commerceLayouts.find((kind) => page.slug === commerceSlug(kind));
}

export function commercePage(
  pages: Page[],
  channel: string,
  kind: CommerceLayout,
) {
  return effectivePages(
    pages.filter((page) => layoutKind(page) === kind),
    channel,
  ).find((page) => page.status !== "archived");
}
