/** One app-owned document contract for manual editing, agents, API/MCP and the storefront renderer. */
import type { LocalizedText } from "../../../frontend/src/shared/i18n/content-language";
import type { RichBlock } from "../../../frontend/src/shared/content/RichDescription";
import type { FormField } from "../../../frontend/src/shared/apps/form-contract";
import type {
  BrandTheme,
  MotionIntensity,
} from "../../../frontend/src/kit/tokens";
export type { FormField };
export type BlockKind =
  | "hero"
  | "text"
  | "products"
  | "image"
  | "form"
  | "articles"
  | "app"
  | "native"
  | "part"
  | "global"
  | "columns";
/** A storefront-kit part placed on a page: its contract id/version and builder configuration. */
export type PartRef = {
  id: string;
  version: number;
  config: Record<string, unknown>;
};
/** Viewport a style applies to: `base` for every viewport, `tablet` and `mobile` override it. */
export type Breakpoint = "base" | "tablet" | "mobile";
export const breakpoints: Breakpoint[] = ["base", "tablet", "mobile"];
/** Bounded section appearance; no CSS strings, every value is a token the renderer maps. */
export type SectionStyle = {
  padding?: number;
  align?: "start" | "center" | "end";
  columns?: number;
  /** Column span in the page's six-column grid: full, half, a third or two thirds. */
  width?: "full" | "half" | "third" | "two-thirds";
  tone?: "default" | "muted" | "accent" | "inverted";
  hidden?: boolean;
  /** Image crop: aspect ratio token and focal point (percent from the left/top). */
  ratio?: "auto" | "square" | "portrait" | "landscape" | "wide";
  focalX?: number;
  focalY?: number;
  /** Entrance motion of the section on the Batch M motion tokens (read from base). */
  motion?: "none" | "fade" | "rise" | "zoom" | "blur" | "slide";
  /** Scroll-driven keyframes for this viewport: from/to between start and end of the section's pass (percent). */
  scroll?: ScrollScene | null;
};
/** One animatable frame; opacity and scale in percent, x/y in px, rotate in degrees, blur in px. */
export type SceneFrame = {
  opacity?: number;
  x?: number;
  y?: number;
  scale?: number;
  rotate?: number;
  blur?: number;
};
export type ScrollScene = {
  start: number;
  end: number;
  from: SceneFrame;
  to: SceneFrame;
};
/** Bounds of every scene property; the browser and the server check the same ranges. */
export const sceneBounds: Record<keyof SceneFrame, [number, number]> = {
  opacity: [0, 100],
  x: [-400, 400],
  y: [-400, 400],
  scale: [50, 150],
  rotate: [-30, 30],
  blur: [0, 24],
};
/** A button or link target: an owned product, page, category or a safe URL. */
/** One column of a `columns` section: its span (of six) per viewport and the sections inside it. */
export type Cell = {
  id: string;
  span?: Partial<Record<Breakpoint, number>>;
  blocks: Block[];
};
export type SiteLink = {
  kind: "product" | "page" | "category" | "url";
  target: string;
  label?: LocalizedText;
};
/** One shop navigation entry in the header. */
export type NavItem = { id: string; label: LocalizedText; link: SiteLink };
/** Header announcement, navigation and footer text the home page carries for the whole shop. */
export type Chrome = {
  announcement?: LocalizedText;
  navigation?: NavItem[];
  footer?: LocalizedText;
};
export type Block = {
  id: string;
  kind: BlockKind;
  text: LocalizedText;
  rich: Record<string, RichBlock[]> | null;
  image: string;
  caption?: LocalizedText;
  imageAlt?: LocalizedText;
  products: string[];
  productMode?: "all" | "selected";
  fields: FormField[];
  extension?: { app: string; surface: string } | null;
  part?: PartRef | null;
  /** Per-breakpoint appearance; `tablet`/`mobile` override `base`. */
  style?: Partial<Record<Breakpoint, SectionStyle>>;
  /** The section's call-to-action target. */
  link?: SiteLink;
  /** For `kind: "global"`: the slug (`global-…`) of the reusable section page it shows. */
  global?: string;
  /** For `kind: "columns"`: one to six columns holding sections. */
  cells?: Cell[];
  /** Set by a person only: a model or an external agent may not change, move or remove this section. */
  protected?: boolean;
};
export type Theme = {
  accent?: string | null;
  background?: string | null;
  foreground?: string | null;
  font?: "sans" | "serif" | "mono" | null;
  radius?: number | null;
  spacing?: number | null;
  columns?: number | null;
  /** Motion intensity of the shop; missing keeps the static storefront. */
  motion?: MotionIntensity | null;
  /** The brand token document; only home pages carry one, and it themes the whole shop. */
  brand?: BrandTheme | null;
  /** Header announcement, navigation and footer; home pages only, like the brand. */
  chrome?: Chrome | null;
};
export type PageFields = {
  channel: string;
  slug: string;
  title: LocalizedText;
  kind: "page" | "landing" | "blog" | "article" | "form";
  status: "draft" | "published" | "archived";
  starts_at: string | null;
  content: { blocks: Block[] };
  theme: Theme;
  seo: { description?: LocalizedText } | null;
  author: string | null;
  category: string | null;
};
export type Page = PageFields & { id: string; revision: number };
export const fonts = {
  sans: "Inter, system-ui, sans-serif",
  serif: "Georgia, serif",
  mono: "ui-monospace, monospace",
};
export const defaultTheme: Required<Theme> = {
  accent: "#0877e8",
  background: "#ffffff",
  foreground: "#14283d",
  font: "sans",
  radius: 18,
  spacing: 40,
  columns: 3,
  motion: null,
  brand: null,
  chrome: null,
};
export const appPath = "/api/apps/site_builder/actions/";
export function newBlock(
  kind: BlockKind,
  language: string,
  label: string,
): Block {
  return {
    id: `block_${crypto.randomUUID().replaceAll("-", "").slice(0, 16)}`,
    kind,
    text: { [language]: label },
    rich: null,
    image: "",
    products: [],
    productMode: "all",
    fields: [],
  };
}
export function newPage(
  channel: string,
  language: string,
  title: string,
  kind: PageFields["kind"] = "page",
): Page {
  return {
    id: `page_${crypto.randomUUID().replaceAll("-", "").slice(0, 16)}`,
    revision: 0,
    channel,
    slug: `page-${crypto.randomUUID().slice(0, 8)}`,
    title: { [language]: title },
    kind,
    status: "draft",
    starts_at: null,
    content: {
      blocks: [
        newBlock(
          kind === "blog" ? "articles" : kind === "form" ? "form" : "hero",
          language,
          title,
        ),
      ],
    },
    theme: {},
    seo: null,
    author: null,
    category: null,
  };
}
export function pageFields(page: Page): PageFields {
  const { id: _id, revision: _revision, ...fields } = page;
  return fields;
}
export function inheritedTheme(pages: Page[], channel: string): Theme {
  const global = pages.find((p) => p.channel === "*" && p.slug === "home");
  const local = pages.find((p) => p.channel === channel && p.slug === "home");
  return {
    ...defaultTheme,
    ...explicitTheme(global?.theme),
    ...explicitTheme(local?.theme),
  };
}
export function effectivePages(pages: Page[], channel: string): Page[] {
  const map = new Map<string, Page>();
  pages.filter((p) => p.channel === "*").forEach((p) => map.set(p.slug, p));
  pages.filter((p) => p.channel === channel).forEach((p) => map.set(p.slug, p));
  return [...map.values()];
}
export function moveBlock(blocks: Block[], from: number, to: number): Block[] {
  const next = [...blocks];
  if (from < 0 || to < 0 || from >= next.length || to >= next.length)
    return next;
  next.splice(to, 0, next.splice(from, 1)[0]);
  return next;
}

/** Null means inherit rather than an invalid CSS token. */
export function explicitTheme(theme?: Theme): Theme {
  return Object.fromEntries(
    Object.entries(theme ?? {}).filter(([, value]) => value != null),
  );
}

/** Normalize optional component fields from API/agent documents at the app boundary. */
export function normalizePage(page: Page): Page {
  return {
    ...page,
    content: {
      blocks: page.content.blocks.map((b) => ({
        ...b,
        text: b.text ?? {},
        rich: b.rich ?? null,
        image: b.image ?? "",
        products: b.products ?? [],
        fields: b.fields ?? [],
      })),
    },
  };
}
