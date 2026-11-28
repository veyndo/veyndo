/** The cinematic element catalogue: typed, versioned configurations (zod → JSON Schema for the server), defaults filled from the shop, and the performance budget each element costs. */
import { z } from "zod";

/** Text per content language; a missing language inherits the main one. */
const text = (max: number) =>
  z.record(z.string().min(2).max(35), z.string().max(max));
/** An owned page image, product media, bundled demo media or an HTTPS image (checked by the server). */
const media = z.string().min(1).max(2000).meta({ format: "site-image" });
/** An HTTPS MP4/WebM video; it always needs a poster image. */
const video = z.string().min(1).max(2000).meta({ format: "video-url" });
const productId = z.string().min(1).max(200).meta({ format: "product-id" });
/** A button target, checked like section links (owned products, page slugs, safe URLs). */
const link = z
  .object({
    kind: z.enum(["product", "page", "category", "url"]),
    target: z.string().min(1).max(2000),
    label: text(80).optional(),
  })
  .meta({ format: "site-link" });
const percent = z.number().int().min(0).max(100);

/** One placeable cinematic element: id, version, configuration contract and its cost in the page budget. */
export type CinematicElement = {
  id: string;
  version: number;
  config: z.ZodObject;
  /** Heavy media an element loads (images, frames, video), counted against the page budget. */
  weight: (config: Record<string, unknown>) => number;
  /** Whether the element animates by itself (marquee, slider autoplay, scroll scenes). */
  animated: boolean;
};
const define = (e: CinematicElement) => e;
const count = (value: unknown) => (Array.isArray(value) ? value.length : 0);

export const cinematicElements = [
  define({
    id: "cinema-hero",
    version: 1,
    animated: false,
    config: z.object({
      headline: text(120),
      subline: text(240).optional(),
      image: media.optional(),
      video: video.optional(),
      poster: media.optional(),
      overlay: z.number().int().min(0).max(90).default(35),
      height: z.enum(["screen", "tall", "medium"]).default("screen"),
      align: z.enum(["start", "center", "end"]).default("center"),
      cta: link.optional(),
    }),
    weight: (c) => (c.video ? 3 : c.image ? 1 : 0),
  }),
  define({
    id: "cinema-scroll-story",
    version: 1,
    animated: true,
    config: z.object({
      steps: z
        .array(
          z.object({
            title: text(120),
            body: text(400).optional(),
            image: media.optional(),
          }),
        )
        .min(2)
        .max(8),
      side: z.enum(["start", "end"]).default("start"),
    }),
    weight: (c) =>
      (c.steps as { image?: string }[] | undefined)?.filter((s) => s.image)
        .length ?? 0,
  }),
  define({
    id: "cinema-parallax",
    version: 1,
    animated: true,
    config: z.object({
      headline: text(120).optional(),
      layers: z
        .array(
          z.object({
            image: media,
            depth: z.number().int().min(-100).max(100).default(30),
          }),
        )
        .min(1)
        .max(4),
    }),
    weight: (c) => count(c.layers),
  }),
  define({
    id: "cinema-text-reveal",
    version: 1,
    animated: true,
    config: z.object({
      text: text(400),
      unit: z.enum(["word", "line"]).default("word"),
      size: z.enum(["m", "l", "xl"]).default("l"),
    }),
    weight: () => 0,
  }),
  define({
    id: "cinema-sequence",
    version: 1,
    animated: true,
    config: z.object({
      frames: z.array(media).min(2).max(24),
      caption: text(200).optional(),
    }),
    weight: (c) => Math.ceil(count(c.frames) / 4),
  }),
  define({
    id: "cinema-lookbook",
    version: 1,
    animated: false,
    config: z.object({
      image: media,
      headline: text(120).optional(),
      hotspots: z
        .array(z.object({ productId, x: percent, y: percent }))
        .min(1)
        .max(8),
    }),
    weight: () => 1,
  }),
  define({
    id: "cinema-slider",
    version: 1,
    animated: true,
    config: z.object({
      slides: z
        .array(
          z.object({
            image: media,
            headline: text(120).optional(),
            link: link.optional(),
          }),
        )
        .min(1)
        .max(8),
      autoplay: z.boolean().default(false),
      interval: z.number().int().min(3).max(12).default(6),
    }),
    weight: (c) => count(c.slides),
  }),
  define({
    id: "cinema-split",
    version: 1,
    animated: false,
    config: z.object({
      image: media,
      headline: text(120),
      body: text(600).optional(),
      side: z.enum(["start", "end"]).default("start"),
      cta: link.optional(),
    }),
    weight: () => 1,
  }),
  define({
    id: "cinema-marquee",
    version: 1,
    animated: true,
    config: z.object({
      items: z.array(text(80)).min(1).max(10),
      speed: z.enum(["slow", "normal", "fast"]).default("normal"),
    }),
    weight: () => 0,
  }),
  define({
    id: "cinema-countdown",
    version: 1,
    animated: true,
    config: z.object({
      headline: text(120),
      endsAt: z.string().min(20).max(30).meta({ format: "date-time" }),
      tone: z.enum(["accent", "inverted", "muted"]).default("accent"),
      cta: link.optional(),
    }),
    weight: () => 0,
  }),
  define({
    id: "cinema-quote",
    version: 1,
    animated: false,
    config: z.object({
      quote: text(400),
      author: z.string().min(1).max(80),
      source: text(120).optional(),
    }),
    weight: () => 0,
  }),
  define({
    id: "cinema-spotlight",
    version: 1,
    animated: false,
    config: z.object({
      productId: productId.optional(),
      category: z.string().min(1).max(200).optional(),
      headline: text(120).optional(),
      body: text(400).optional(),
      image: media.optional(),
    }),
    weight: (c) => (c.image ? 1 : 0),
  }),
  define({
    id: "cinema-stage",
    version: 1,
    animated: true,
    config: z.object({
      rows: z.number().int().min(4).max(12).default(6),
      items: z
        .array(
          z.object({
            kind: z.enum(["text", "image", "button", "shape", "app"]),
            x: z.number().int().min(1).max(12),
            y: z.number().int().min(1).max(12),
            w: z.number().int().min(1).max(12),
            h: z.number().int().min(1).max(12),
            text: text(200).optional(),
            image: media.optional(),
            link: link.optional(),
            /** An installed app's storefront element (kind app), placed and animated like native items. */
            element: z
              .object({
                app: z.string().min(1).max(32),
                surface: z.string().min(1).max(32),
              })
              .optional(),
            tone: z
              .enum(["default", "accent", "inverted", "muted"])
              .default("default"),
            size: z.enum(["s", "m", "l", "xl"]).default("m"),
            motion: z
              .enum(["none", "fade", "rise", "zoom", "slide", "blur"])
              .default("none"),
            delay: z.number().int().min(0).max(2000).default(0),
          }),
        )
        .min(1)
        .max(16),
    }),
    weight: (c) =>
      (c.items as { image?: string }[] | undefined)?.filter((i) => i.image)
        .length ?? 0,
  }),
] as const satisfies readonly CinematicElement[];

export type CinematicId = (typeof cinematicElements)[number]["id"];
export const cinematicElement = (id: string): CinematicElement | undefined =>
  (cinematicElements as readonly CinematicElement[]).find((e) => e.id === id);
export const isCinematic = (id: string | undefined) =>
  !!id && id.startsWith("cinema-");
/** The heavy media a page may load across all cinematic sections before the quality panel warns. */
export const mediaBudget = 12;
/** Parses one configuration; defaults fill missing optional settings. */
export function parseCinematic(id: string, config: unknown) {
  const element = cinematicElement(id);
  if (!element) return { ok: false as const };
  const parsed = element.config.safeParse(config);
  return parsed.success
    ? { ok: true as const, config: parsed.data as Record<string, unknown> }
    : { ok: false as const };
}
/** What the server validates for each element. */
export const cinematicSchemas = () =>
  Object.fromEntries(
    cinematicElements.map((e) => [
      e.id,
      {
        version: e.version,
        config: z.toJSONSchema(e.config, {
          target: "draft-2020-12",
          io: "input",
        }),
      },
    ]),
  );
