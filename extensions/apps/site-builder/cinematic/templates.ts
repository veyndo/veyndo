/** Ready-made cinematic experiences and element defaults, filled with the shop's real products, media and content languages; every result is an ordinary page of typed sections, fully editable afterwards. */
import { mediaImage } from "../../../../frontend/src/shared/media/product-media";
import { newBlock, newPage, type Block, type Page } from "../model";
import type { SiteProduct } from "../Renderer";
import { bundled, type CopyKey } from "./template-copy";
import { cinematicElement } from "./elements";

/** What a template may use: the shop's catalogue and languages, never invented content. */
export type Shop = {
  products: SiteProduct[];
  locales: string[];
  mainLocale: string;
  channel: string;
  /** Milliseconds since the epoch; countdowns end a week later. */
  now: number;
};
const safe = (url: string) =>
  url.startsWith("/store-api/") ||
  url.startsWith("/media/demo/") ||
  url.startsWith("https://");
/** Products with a usable image, in catalogue order (sold-out last). */
export function showcase(shop: Shop) {
  return shop.products
    .map((p) => ({ product: p, image: mediaImage(p.media) }))
    .filter((x) => x.image && safe(x.image))
    .sort(
      (a, b) => Number(a.product.stock === 0) - Number(b.product.stock === 0),
    );
}
const words = (shop: Shop) => (key: CopyKey, values?: Record<string, string>) =>
  bundled(key, shop.locales, shop.mainLocale, values);
const later = (shop: Shop, days: number) =>
  new Date(shop.now + days * 86400000).toISOString().replace(/\.\d+Z$/, "Z");

/** A sensible first configuration for one element, from the shop's own products. */
export function elementDefaults(
  id: string,
  shop: Shop,
): Record<string, unknown> | null {
  const t = words(shop),
    items = showcase(shop),
    first = items[0],
    image = first?.image;
  const link = first
    ? { kind: "product", target: first.product.id, label: t("shopNow") }
    : undefined;
  switch (id) {
    case "cinema-hero":
      return {
        headline: t("seasonHeadline"),
        subline: t("seasonSubline"),
        ...(image ? { image } : {}),
        overlay: 35,
        height: "screen",
        align: "center",
        ...(link ? { cta: link } : {}),
      };
    case "cinema-scroll-story":
      return {
        steps: (["1", "2", "3"] as const).map((n, i) => ({
          title: t(`storyStep${n}` as CopyKey),
          body: t(`storyStep${n}Body` as CopyKey),
          ...(items[i]?.image ? { image: items[i].image } : {}),
        })),
        side: "start",
      };
    case "cinema-parallax":
      return image
        ? { headline: t("brandHeadline"), layers: [{ image, depth: 40 }] }
        : null;
    case "cinema-text-reveal":
      return { text: t("revealLaunch"), unit: "word", size: "l" };
    case "cinema-sequence":
      return items.length >= 2
        ? { frames: items.slice(0, 8).map((x) => x.image) }
        : null;
    case "cinema-lookbook":
      return image
        ? {
            image,
            headline: t("lookbookTitle"),
            hotspots: items.slice(0, 3).map((x, i) => ({
              productId: x.product.id,
              x: 30 + i * 20,
              y: 40 + (i % 2) * 20,
            })),
          }
        : null;
    case "cinema-slider":
      return items.length
        ? {
            slides: items.slice(0, 4).map((x) => ({
              image: x.image,
              headline: bundled("discover", shop.locales, shop.mainLocale),
              link: {
                kind: "product",
                target: x.product.id,
                label: t("shopNow"),
              },
            })),
            autoplay: false,
            interval: 6,
          }
        : null;
    case "cinema-split":
      return image
        ? {
            image,
            headline: t("brandHeadline"),
            body: t("brandBody"),
            side: "start",
            ...(link ? { cta: link } : {}),
          }
        : null;
    case "cinema-marquee":
      return {
        items: [t("marquee1"), t("marquee2"), t("marquee3")],
        speed: "normal",
      };
    case "cinema-countdown":
      return {
        headline: t("offerEnds"),
        endsAt: later(shop, 7),
        tone: "accent",
        ...(link ? { cta: link } : {}),
      };
    case "cinema-quote":
      return {
        quote: t("quotePlaceholder"),
        author: bundled("quoteAuthor", [shop.mainLocale], shop.mainLocale)[
          shop.mainLocale
        ],
      };
    case "cinema-spotlight":
      return first
        ? { productId: first.product.id, body: t("launchSubline") }
        : null;
    case "cinema-stage":
      return {
        rows: 6,
        items: [
          {
            kind: "text",
            x: 1,
            y: 1,
            w: 4,
            h: 1,
            text: t("stageKicker"),
            tone: "accent",
            size: "m",
            motion: "fade",
            delay: 0,
          },
          {
            kind: "text",
            x: 1,
            y: 2,
            w: 6,
            h: 2,
            text: t("seasonHeadline"),
            tone: "default",
            size: "xl",
            motion: "rise",
            delay: 120,
          },
          ...(image
            ? [
                {
                  kind: "image",
                  x: 7,
                  y: 1,
                  w: 6,
                  h: 6,
                  image,
                  tone: "default",
                  size: "m",
                  motion: "zoom",
                  delay: 200,
                },
              ]
            : []),
          ...(link
            ? [
                {
                  kind: "button",
                  x: 1,
                  y: 5,
                  w: 3,
                  h: 1,
                  link,
                  tone: "default",
                  size: "m",
                  motion: "rise",
                  delay: 320,
                },
              ]
            : []),
        ],
      };
  }
  return null;
}
/** A section holding one cinematic element. */
export function cinematicBlock(
  id: string,
  config: Record<string, unknown>,
  blockId: string,
  shop: Shop,
): Block {
  return {
    ...newBlock("part", shop.mainLocale, ""),
    id: blockId,
    text: {},
    part: { id, version: cinematicElement(id)?.version ?? 1, config },
  };
}

type Recipe = (
  shop: Shop,
) => [string, Record<string, unknown> | null, Block["style"]?][];
const fade = (y = 60): Block["style"] => ({
  base: { scroll: { start: 0, end: 45, from: { opacity: 0, y }, to: {} } },
});
const zoomOut: Block["style"] = {
  base: {
    scroll: { start: 10, end: 90, from: { scale: 112 }, to: { scale: 100 } },
  },
};

const recipes: Record<string, Recipe> = {
  launch: (shop) => {
    const t = words(shop),
      items = showcase(shop),
      hero = items[0];
    return [
      [
        "cinema-hero",
        {
          ...elementDefaults("cinema-hero", shop),
          headline: t("launchHeadline", { product: hero?.product.name ?? "" }),
          subline: t("launchSubline"),
        },
        zoomOut,
      ],
      ["cinema-text-reveal", elementDefaults("cinema-text-reveal", shop)],
      ["cinema-scroll-story", elementDefaults("cinema-scroll-story", shop)],
      ["cinema-spotlight", elementDefaults("cinema-spotlight", shop), fade()],
      ["cinema-countdown", elementDefaults("cinema-countdown", shop)],
    ];
  },
  lookbook: (shop) => [
    [
      "cinema-hero",
      {
        ...elementDefaults("cinema-hero", shop),
        headline: words(shop)("lookbookHeadline"),
        height: "tall",
      },
    ],
    ["cinema-lookbook", elementDefaults("cinema-lookbook", shop), fade(40)],
    ["cinema-sequence", elementDefaults("cinema-sequence", shop)],
    ["cinema-slider", elementDefaults("cinema-slider", shop), fade(40)],
  ],
  season: (shop) => [
    ["cinema-marquee", elementDefaults("cinema-marquee", shop)],
    ["cinema-hero", elementDefaults("cinema-hero", shop), zoomOut],
    ["cinema-stage", elementDefaults("cinema-stage", shop)],
    ["cinema-countdown", elementDefaults("cinema-countdown", shop)],
    ["cinema-slider", elementDefaults("cinema-slider", shop), fade(40)],
  ],
  brand: (shop) => [
    ["cinema-parallax", elementDefaults("cinema-parallax", shop)],
    [
      "cinema-text-reveal",
      {
        ...elementDefaults("cinema-text-reveal", shop),
        text: words(shop)("brandReveal"),
        size: "xl",
      },
    ],
    ["cinema-split", elementDefaults("cinema-split", shop), fade()],
    ["cinema-scroll-story", elementDefaults("cinema-scroll-story", shop)],
    ["cinema-quote", elementDefaults("cinema-quote", shop)],
  ],
  drop: (shop) => {
    const t = words(shop);
    return [
      [
        "cinema-hero",
        {
          ...elementDefaults("cinema-hero", shop),
          headline: t("dropHeadline"),
          subline: t("dropSubline"),
          height: "screen",
        },
        zoomOut,
      ],
      [
        "cinema-countdown",
        {
          ...elementDefaults("cinema-countdown", shop),
          headline: t("dropCountdown"),
          tone: "inverted",
          endsAt: later(shop, 3),
        },
      ],
      ["cinema-sequence", elementDefaults("cinema-sequence", shop)],
      ["cinema-marquee", elementDefaults("cinema-marquee", shop)],
    ];
  },
  gifts: (shop) => {
    const t = words(shop),
      items = showcase(shop);
    return [
      [
        "cinema-hero",
        {
          ...elementDefaults("cinema-hero", shop),
          headline: t("giftHeadline"),
          height: "tall",
        },
      ],
      [
        "cinema-text-reveal",
        {
          ...elementDefaults("cinema-text-reveal", shop),
          text: t("giftReveal"),
        },
      ],
      ...items
        .slice(0, 3)
        .map((x, i): [string, Record<string, unknown>, Block["style"]] => [
          "cinema-spotlight",
          {
            productId: x.product.id,
            headline: t("giftFor"),
            body: t("launchSubline"),
          },
          fade(i % 2 ? 40 : 80),
        ]),
      ["cinema-lookbook", elementDefaults("cinema-lookbook", shop)],
    ];
  },
};
/** The six experience templates in gallery order. */
export const experienceTemplates = [
  "launch",
  "lookbook",
  "season",
  "brand",
  "drop",
  "gifts",
] as const;
export type ExperienceTemplate = (typeof experienceTemplates)[number];

/** The sections of one template for this shop; elements without the media they need are left out. */
export function templateBlocks(
  template: ExperienceTemplate,
  shop: Shop,
): Block[] {
  return recipes[template](shop)
    .filter(([, config]) => !!config)
    .map(([id, config, style], i) => ({
      ...cinematicBlock(id, config!, `${template}_${i + 1}`, shop),
      ...(style ? { style } : {}),
    }));
}
/** The page title of each template, in every enabled language with bundled copy. */
const titles: Record<ExperienceTemplate, CopyKey> = {
  launch: "titleLaunch",
  lookbook: "titleLookbook",
  season: "titleSeason",
  brand: "titleBrand",
  drop: "titleDrop",
  gifts: "titleGifts",
};
/** A new private landing page from one template, with the motion of the shop turned on (expressive) unless it chose otherwise. */
export function templatePage(template: ExperienceTemplate, shop: Shop): Page {
  const page = newPage(shop.channel, shop.mainLocale, "", "landing");
  page.title = bundled(titles[template], shop.locales, shop.mainLocale);
  page.slug = `${template}-${crypto.randomUUID().slice(0, 6)}`;
  page.content.blocks = templateBlocks(template, shop);
  page.theme = { ...page.theme, motion: page.theme.motion ?? "expressive" };
  return page;
}
