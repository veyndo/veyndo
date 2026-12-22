/** Every edit command: apply, validation refusal and exact inverse; the same cases are written to `command-fixtures.json` and replayed by the Rust validator. */
import { readFileSync, writeFileSync } from "node:fs";
import {
  expect,
  it,
} from "../../../../frontend/tests/unit/package-test-support";
import {
  applyCommand,
  applyCommands,
  commandOps,
  commandTarget,
  effectiveStyle,
  hasOverride,
  inverseOf,
  protection,
  safeHref,
  CommandError,
  type Command,
  type EditablePage,
} from "../commands";
import { canonicalPage, diffPages } from "../commands-diff";
import type { Block } from "../model";

const block = (
  id: string,
  kind: Block["kind"],
  extra: Partial<Block> = {},
): Block => ({
  id,
  kind,
  text: { "en-GB": `${id} text` },
  rich: null,
  image: "",
  products: [],
  fields: [],
  ...extra,
});
const page: EditablePage = {
  channel: "default",
  slug: "home",
  title: { "en-GB": "Home" },
  kind: "page",
  status: "draft",
  starts_at: null,
  content: {
    blocks: [
      block("hero", "hero", {
        text: { "en-GB": "Welcome", "de-DE": "Willkommen" },
      }),
      block("intro", "text", {
        rich: { "en-GB": [{ type: "paragraph", text: "Hello" }] },
      }),
      block("grid", "products", { products: ["bag"], productMode: "selected" }),
      block("photo", "image", {
        image: "https://images.example/chair.jpg",
        imageAlt: { "en-GB": "Chair" },
      }),
      block("signup", "form", {
        fields: [
          {
            id: "email",
            kind: "email",
            required: true,
            label: { "en-GB": "Email" },
          },
        ],
      }),
      block("spot", "part", {
        part: { id: "product-card", version: 1, config: { productId: "bag" } },
      }),
    ],
  },
  theme: { accent: "#0877e8" },
  seo: null,
  author: null,
  category: null,
};
const layout: EditablePage = {
  ...page,
  slug: "layout-product",
  content: {
    blocks: ["purchase", "details", "assistance", "reviews"].map((id) =>
      block(id, "native"),
    ),
  },
};
const limits = { languages: ["en-GB", "de-DE"] };
type Case = {
  name: string;
  page: "home" | "layout" | "about" | "columns" | "guarded";
  command: Command;
  error?: string;
};
const about = { ...page, slug: "about" };
// A page with a two-column section holding sections.
const columns: EditablePage = {
  ...page,
  slug: "story",
  content: {
    blocks: [
      block("hero", "hero"),
      block("split", "columns", {
        cells: [
          {
            id: "left",
            span: { base: 4 },
            blocks: [block("inside_a", "text")],
          },
          { id: "right", blocks: [block("inside_b", "image")] },
        ],
      }),
      block("story", "text"),
    ],
  },
};
// Sections a merchant protected: one on the page, one inside a column.
const guarded: EditablePage = structuredClone(columns);
guarded.content.blocks[0].protected = true;
guarded.content.blocks[1].cells![0].blocks[0].protected = true;
const pages = { home: page, layout, about, columns, guarded };
const ok = (
  name: string,
  command: Command,
  on: Case["page"] = "home",
): Case => ({
  name,
  page: on,
  command,
});
const no = (
  name: string,
  command: Command,
  error: string,
  on: Case["page"] = "home",
): Case => ({
  name,
  page: on,
  command,
  error,
});
const cases: Case[] = [
  ok("insert at start", {
    op: "insertSection",
    at: 0,
    block: block("banner", "text"),
  }),
  ok("insert a minimal agent section", {
    op: "insertSection",
    at: 1,
    block: {
      id: "quote",
      kind: "text",
      text: { "en-GB": "Loved it" },
    } as unknown as Block,
  }),
  ok("insert at end", {
    op: "insertSection",
    at: 6,
    block: block("tail", "image"),
  }),
  no(
    "insert beyond end",
    { op: "insertSection", at: 7, block: block("x", "text") },
    "outOfRange",
  ),
  no(
    "insert duplicate id",
    { op: "insertSection", at: 0, block: block("hero", "text") },
    "duplicateId",
  ),
  no(
    "insert invalid id",
    { op: "insertSection", at: 0, block: block("Bad-Id", "text") },
    "invalidId",
  ),
  no(
    "insert native section",
    { op: "insertSection", at: 0, block: block("purchase", "native") },
    "nativeSection",
  ),
  ok("move forward", { op: "moveSection", target: "hero", to: 3 }),
  ok("move backward", { op: "moveSection", target: "spot", to: 0 }),
  ok(
    "move native section",
    { op: "moveSection", target: "reviews", to: 0 },
    "layout",
  ),
  no(
    "move out of range",
    { op: "moveSection", target: "hero", to: 6 },
    "outOfRange",
  ),
  no(
    "move unknown",
    { op: "moveSection", target: "ghost", to: 0 },
    "unknownTarget",
  ),
  ok("remove", { op: "removeSection", target: "intro" }),
  no(
    "remove native",
    { op: "removeSection", target: "details" },
    "nativeSection",
    "layout",
  ),
  ok("duplicate", {
    op: "duplicateSection",
    target: "photo",
    id: "photo_copy",
  }),
  no(
    "duplicate to existing id",
    { op: "duplicateSection", target: "photo", id: "hero" },
    "duplicateId",
  ),
  ok("set text", {
    op: "setText",
    target: "hero",
    language: "en-GB",
    value: "Spring is here",
  }),
  ok("set empty text", {
    op: "setText",
    target: "hero",
    language: "de-DE",
    value: "",
  }),
  ok("inherit text", {
    op: "setText",
    target: "hero",
    language: "de-DE",
    value: null,
  }),
  ok(
    "rename native section",
    { op: "setText", target: "details", language: "en-GB", value: "About it" },
    "layout",
  ),
  no(
    "text in disabled language",
    { op: "setText", target: "hero", language: "fr-FR", value: "Bonjour" },
    "invalidLanguage",
  ),
  no(
    "text too long",
    {
      op: "setText",
      target: "hero",
      language: "en-GB",
      value: "x".repeat(2001),
    },
    "invalidValue",
  ),
  ok("set rich text", {
    op: "setRichText",
    target: "intro",
    language: "de-DE",
    value: [{ type: "paragraph", text: "Hallo" }],
  }),
  ok("clear rich text", {
    op: "setRichText",
    target: "intro",
    language: "en-GB",
    value: null,
  }),
  ok("set image", {
    op: "setImage",
    target: "photo",
    image: "/store-api/media/chair-2",
  }),
  no(
    "unsafe image",
    { op: "setImage", target: "photo", image: "javascript:alert(1)" },
    "invalidValue",
  ),
  ok("set alt", {
    op: "setAlt",
    target: "photo",
    language: "de-DE",
    value: "Stuhl",
  }),
  ok("remove alt", {
    op: "setAlt",
    target: "photo",
    language: "en-GB",
    value: null,
  }),
  ok("set caption", {
    op: "setCaption",
    target: "photo",
    language: "en-GB",
    value: "Oak, hand finished",
  }),
  ok("set base style", {
    op: "setStyle",
    target: "hero",
    breakpoint: "base",
    style: { padding: 96, align: "center", tone: "accent" },
  }),
  ok("set mobile override", {
    op: "setStyle",
    target: "grid",
    breakpoint: "mobile",
    style: { columns: 1, hidden: false },
  }),
  ok("set half width", {
    op: "setStyle",
    target: "photo",
    breakpoint: "base",
    style: { width: "half" },
  }),
  no(
    "style out of bounds",
    {
      op: "setStyle",
      target: "hero",
      breakpoint: "base",
      style: { padding: 400 },
    },
    "invalidValue",
  ),
  no(
    "style unknown key",
    {
      op: "setStyle",
      target: "hero",
      breakpoint: "base",
      style: { css: "x" } as never,
    },
    "invalidValue",
  ),
  no(
    "style on native",
    {
      op: "setStyle",
      target: "details",
      breakpoint: "base",
      style: { padding: 8 },
    },
    "nativeSection",
    "layout",
  ),
  ok("select products", {
    op: "setProducts",
    target: "grid",
    mode: "selected",
    products: ["bag", "mug"],
  }),
  ok("all products", {
    op: "setProducts",
    target: "grid",
    mode: "all",
    products: [],
  }),
  no(
    "too many products",
    {
      op: "setProducts",
      target: "grid",
      mode: "selected",
      products: Array.from({ length: 25 }, (_, i) => `p${i}`),
    },
    "invalidValue",
  ),
  ok("link to product", {
    op: "setLink",
    target: "hero",
    link: {
      kind: "product",
      target: "bag",
      label: { "en-GB": "Shop the bag" },
    },
  }),
  ok("link to url", {
    op: "setLink",
    target: "intro",
    link: { kind: "url", target: "https://example.com/story" },
  }),
  ok("link to page", {
    op: "setLink",
    target: "intro",
    link: { kind: "page", target: "about-us" },
  }),
  no(
    "script link",
    {
      op: "setLink",
      target: "intro",
      link: { kind: "url", target: "javascript:alert(1)" },
    },
    "invalidValue",
  ),
  no(
    "protocol-relative link",
    {
      op: "setLink",
      target: "intro",
      link: { kind: "url", target: "//evil.example" },
    },
    "invalidValue",
  ),
  ok("part config", {
    op: "setPart",
    target: "spot",
    config: { productId: "mug" },
  }),
  no(
    "part config on text",
    { op: "setPart", target: "intro", config: {} },
    "wrongKind",
  ),
  ok("form fields", { op: "setFields", target: "signup", fields: [] }),
  no(
    "form fields on image",
    { op: "setFields", target: "photo", fields: [] },
    "wrongKind",
  ),
  ok("protect a section", {
    op: "setProtected",
    target: "hero",
    protected: true,
  }),
  ok(
    "protect a native section",
    { op: "setProtected", target: "reviews", protected: true },
    "layout",
  ),
  ok(
    "lift the protection of a section in a column",
    { op: "setProtected", target: "inside_a", protected: false },
    "guarded",
  ),
  no(
    "protect without a clear choice",
    { op: "setProtected", target: "hero", protected: "yes" } as never,
    "invalidValue",
  ),
  no(
    "protect unknown",
    { op: "setProtected", target: "ghost", protected: true },
    "unknownTarget",
  ),
  // A person edits, copies and removes protected sections like any other; the copy is a new section.
  ok(
    "edit a protected section by hand",
    { op: "setText", target: "hero", language: "en-GB", value: "By hand" },
    "guarded",
  ),
  ok(
    "duplicate a protected section",
    { op: "duplicateSection", target: "hero", id: "hero_copy" },
    "guarded",
  ),
  ok(
    "remove a protected section",
    { op: "removeSection", target: "hero" },
    "guarded",
  ),
  ok("announcement", {
    op: "setChrome",
    part: "announcement",
    language: "en-GB",
    value: "Free shipping this week",
  }),
  ok("footer", {
    op: "setChrome",
    part: "footer",
    language: "de-DE",
    value: "Handgemacht in Leipzig",
  }),
  no(
    "chrome on other page",
    { op: "setChrome", part: "footer", language: "en-GB", value: "x" },
    "homeOnly",
    "about",
  ),
  ok("navigation", {
    op: "setNavigation",
    items: [
      {
        id: "sale",
        label: { "en-GB": "Sale" },
        link: { kind: "category", target: "sale" },
      },
    ],
  }),
  no(
    "navigation duplicate ids",
    {
      op: "setNavigation",
      items: [
        { id: "a", label: {}, link: { kind: "page", target: "a" } },
        { id: "a", label: {}, link: { kind: "page", target: "b" } },
      ],
    },
    "invalidId",
  ),
  ok("theme accent", { op: "setTheme", token: "accent", value: "#c2410c" }),
  ok("theme radius", { op: "setTheme", token: "radius", value: 4 }),
  ok("theme inherit", { op: "setTheme", token: "accent", value: null }),
  ok("theme motion", { op: "setTheme", token: "motion", value: "subtle" }),
  no(
    "theme bad colour",
    { op: "setTheme", token: "accent", value: "red" },
    "invalidValue",
  ),
  no(
    "theme spacing bound",
    { op: "setTheme", token: "spacing", value: 4 },
    "invalidValue",
  ),
  ok("page title", {
    op: "setPageText",
    field: "title",
    language: "de-DE",
    value: "Start",
  }),
  ok("page description", {
    op: "setPageText",
    field: "description",
    language: "en-GB",
    value: "Our shop",
  }),
  ok(
    "page slug",
    { op: "setPageMeta", field: "slug", value: "start" },
    "about",
  ),
  no(
    "page slug invalid",
    { op: "setPageMeta", field: "slug", value: "Not A Slug" },
    "invalidValue",
    "about",
  ),
  ok("page author", { op: "setPageMeta", field: "author", value: "Mia" }),
  ok("two-thirds column with crop, focal point and motion", {
    op: "setStyle",
    target: "photo",
    breakpoint: "base",
    style: {
      width: "two-thirds",
      ratio: "wide",
      focalX: 30,
      focalY: 70,
      motion: "fade",
    },
  }),
  ok("third column on tablet", {
    op: "setStyle",
    target: "intro",
    breakpoint: "tablet",
    style: { width: "third" },
  }),
  no(
    "focal point out of range",
    {
      op: "setStyle",
      target: "photo",
      breakpoint: "base",
      style: { focalX: 101 },
    },
    "invalidValue",
  ),
  ok("insert a reusable section", {
    op: "insertSection",
    at: 0,
    block: {
      ...block("shared", "global"),
      global: "global-free-shipping-a1b2",
    },
  }),
  no(
    "reusable section without its page",
    { op: "insertSection", at: 0, block: block("shared", "global") },
    "invalidValue",
  ),
  no(
    "reusable section with a foreign slug",
    {
      op: "insertSection",
      at: 0,
      block: { ...block("shared", "global"), global: "about-us" },
    },
    "invalidValue",
  ),
  ok("bundled demo image", {
    op: "setImage",
    target: "photo",
    image: "/media/demo/fashion/coat.webp",
  }),
  no(
    "demo image path traversal",
    { op: "setImage", target: "photo", image: "/media/demo/../../secret" },
    "invalidValue",
  ),
  ok("put two sections side by side", {
    op: "nestSections",
    block: block("pair", "columns"),
    cells: [
      { id: "first", span: { base: 4, mobile: 6 }, members: ["intro"] },
      { id: "second", members: ["grid"] },
    ],
  }),
  no(
    "nest sections that are not next to each other",
    {
      op: "nestSections",
      block: block("pair", "columns"),
      cells: [
        { id: "a", members: ["hero"] },
        { id: "b", members: ["grid"] },
      ],
    },
    "invalidValue",
  ),
  no(
    "nest a form",
    {
      op: "nestSections",
      block: block("pair", "columns"),
      cells: [
        { id: "a", members: ["photo"] },
        { id: "b", members: ["signup"] },
      ],
    },
    "wrongKind",
  ),
  ok(
    "take the columns apart",
    { op: "unnestSection", target: "split" },
    "columns",
  ),
  ok(
    "insert into a column",
    {
      op: "insertSection",
      at: 1,
      block: block("note", "text"),
      parent: { section: "split", cell: "left" },
    },
    "columns",
  ),
  no(
    "insert a form into a column",
    {
      op: "insertSection",
      at: 0,
      block: block("ask", "form"),
      parent: { section: "split", cell: "left" },
    },
    "wrongKind",
    "columns",
  ),
  no(
    "insert into a missing column",
    {
      op: "insertSection",
      at: 0,
      block: block("note", "text"),
      parent: { section: "split", cell: "middle" },
    },
    "unknownTarget",
    "columns",
  ),
  ok(
    "drag a section from a column to the page",
    { op: "moveSection", target: "inside_a", to: 0, parent: null },
    "columns",
  ),
  ok(
    "drag a section between columns",
    {
      op: "moveSection",
      target: "inside_a",
      to: 1,
      parent: { section: "split", cell: "right" },
    },
    "columns",
  ),
  ok(
    "drag a page section into a column",
    {
      op: "moveSection",
      target: "story",
      to: 0,
      parent: { section: "split", cell: "left" },
    },
    "columns",
  ),
  no(
    "drag columns into a column",
    {
      op: "moveSection",
      target: "split",
      to: 0,
      parent: { section: "split", cell: "left" },
    },
    "wrongKind",
    "columns",
  ),
  ok(
    "edit text inside a column",
    { op: "setText", target: "inside_b", language: "en-GB", value: "Detail" },
    "columns",
  ),
  ok(
    "remove a section inside a column",
    { op: "removeSection", target: "inside_b" },
    "columns",
  ),
  ok(
    "duplicate inside a column",
    { op: "duplicateSection", target: "inside_a", id: "inside_c" },
    "columns",
  ),
  ok(
    "column span on mobile",
    {
      op: "setCellSpan",
      target: "split",
      cell: "right",
      breakpoint: "mobile",
      span: 6,
    },
    "columns",
  ),
  ok(
    "column span back to default",
    {
      op: "setCellSpan",
      target: "split",
      cell: "left",
      breakpoint: "base",
      span: null,
    },
    "columns",
  ),
  no(
    "column span beyond the grid",
    {
      op: "setCellSpan",
      target: "split",
      cell: "left",
      breakpoint: "base",
      span: 7,
    },
    "invalidValue",
    "columns",
  ),
  // Cinematic elements are checked when placed; scroll scenes are bounded tokens per viewport.
  ok("insert cinematic hero", {
    op: "insertSection",
    at: 1,
    block: block("opening", "part", {
      text: {},
      part: {
        id: "cinema-hero",
        version: 1,
        config: {
          headline: { "en-GB": "Spring" },
          image: "/media/demo/fashion/bag.webp",
          overlay: 40,
        },
      },
    }),
  }),
  no(
    "insert cinematic hero without headline",
    {
      op: "insertSection",
      at: 1,
      block: block("opening", "part", {
        text: {},
        part: { id: "cinema-hero", version: 1, config: { overlay: 40 } },
      }),
    },
    "invalidValue",
  ),
  no(
    "insert cinematic marquee with too many items",
    {
      op: "insertSection",
      at: 1,
      block: block("ticker", "part", {
        text: {},
        part: {
          id: "cinema-marquee",
          version: 1,
          config: {
            items: Array.from({ length: 11 }, () => ({ "en-GB": "x" })),
          },
        },
      }),
    },
    "invalidValue",
  ),
  ok("scroll scene on base", {
    op: "setStyle",
    target: "hero",
    breakpoint: "base",
    style: {
      scroll: { start: 0, end: 40, from: { opacity: 0, y: 80 }, to: {} },
      motion: "blur",
    },
  }),
  ok("scroll scene on mobile", {
    op: "setStyle",
    target: "hero",
    breakpoint: "mobile",
    style: {
      scroll: { start: 10, end: 90, from: { scale: 120 }, to: { scale: 100 } },
    },
  }),
  no(
    "scroll scene that ends before it starts",
    {
      op: "setStyle",
      target: "hero",
      breakpoint: "base",
      style: { scroll: { start: 60, end: 20, from: {}, to: {} } },
    },
    "invalidValue",
  ),
  no(
    "scroll scene beyond bounds",
    {
      op: "setStyle",
      target: "hero",
      breakpoint: "base",
      style: { scroll: { start: 0, end: 50, from: { rotate: 90 }, to: {} } },
    },
    "invalidValue",
  ),
  no(
    "scroll scene with CSS",
    {
      op: "setStyle",
      target: "hero",
      breakpoint: "base",
      style: {
        scroll: {
          start: 0,
          end: 50,
          from: { transform: "skew(9deg)" },
          to: {},
        },
      } as never,
    },
    "invalidValue",
  ),
  no(
    "unknown command",
    { op: "runScript", target: "hero" } as never,
    "unknownCommand",
  ),
];

/** Relative to the frontend runner, like `part-schemas.json`. */
export const commandFixturePath =
  "../extensions/apps/site-builder/tests/command-fixtures.json";

it("covers every command operation with an applied case", () => {
  const covered = new Set(
    cases.filter((c) => !c.error).map((c) => c.command.op),
  );
  expect(commandOps.filter((op) => !covered.has(op))).toEqual([]);
});

it("applies, refuses and inverts every command exactly", () => {
  const fixture = cases.map((c) => {
    const before = pages[c.page];
    if (c.error) {
      let code = "";
      try {
        applyCommand(before, c.command, limits);
      } catch (e) {
        code = (e as CommandError).code;
      }
      expect(code, c.name).toBe(c.error);
      return { name: c.name, page: c.page, command: c.command, error: c.error };
    }
    const after = applyCommand(before, c.command, limits);
    expect(after, c.name).not.toBe(before);
    expect(commandTarget(c.command), c.name).toBeTruthy();
    const inverse = inverseOf(before, c.command);
    const restored = applyCommand(after, inverse, limits);
    expect(canonicalPage(restored), c.name).toEqual(canonicalPage(before));
    return {
      name: c.name,
      page: c.page,
      command: c.command,
      result: JSON.parse(JSON.stringify(after)),
      inverse,
    };
  });
  const document = { limits, pages, cases: fixture };
  const text = JSON.stringify(document, null, 2) + "\n";
  if (process.env.WRITE_COMMAND_FIXTURES)
    writeFileSync(commandFixturePath, text);
  expect(JSON.parse(readFileSync(commandFixturePath, "utf8"))).toEqual(
    JSON.parse(text),
  );
});

it("applies a list atomically and returns inverses in undo order", () => {
  const list: Command[] = [
    { op: "insertSection", at: 1, block: block("quote", "text") },
    { op: "setText", target: "quote", language: "en-GB", value: "Loved it" },
    { op: "moveSection", target: "quote", to: 0 },
  ];
  const { page: after, inverses } = applyCommands(page, list, limits);
  expect(after.content.blocks[0]).toMatchObject({
    id: "quote",
    text: { "en-GB": "Loved it" },
  });
  expect(inverses.map((c) => c.op)).toEqual([
    "moveSection",
    "setText",
    "removeSection",
  ]);
  expect(canonicalPage(applyCommands(after, inverses).page)).toEqual(
    canonicalPage(page),
  );
  const broken = [...list, { op: "removeSection", target: "ghost" } as Command];
  expect(() => applyCommands(page, broken, limits)).toThrow(CommandError);
  try {
    applyCommands(page, broken, limits);
  } catch (e) {
    expect((e as CommandError & { index: number }).index).toBe(3);
  }
});

it("turns any form edit into commands that reproduce it", () => {
  const edited: EditablePage = structuredClone(page);
  edited.content.blocks.reverse();
  edited.content.blocks.splice(2, 1);
  edited.content.blocks.push(
    block("fresh", "text", { link: { kind: "page", target: "faq" } }),
  );
  edited.content.blocks[0] = {
    ...edited.content.blocks[0],
    kind: "text",
  } as Block;
  const hero = edited.content.blocks.find((b) => b.id === "hero")!;
  hero.text = { "en-GB": "New" };
  hero.style = { base: { padding: 24 }, mobile: { align: "center" } };
  hero.image = "https://images.example/hero.jpg";
  hero.imageAlt = { "de-DE": "Held" };
  const grid = edited.content.blocks.find((b) => b.id === "grid");
  if (grid) grid.productMode = undefined;
  edited.theme = {
    radius: 8,
    chrome: {
      announcement: { "en-GB": "Hi" },
      navigation: [
        {
          id: "a",
          label: { "en-GB": "A" },
          link: { kind: "page", target: "a" },
        },
      ],
    },
  };
  edited.title = { "de-DE": "Start" };
  edited.seo = { description: { "en-GB": "Shop" } };
  edited.author = "Mia";
  const commands = diffPages(page, edited);
  expect(canonicalPage(applyCommands(page, commands, limits).page)).toEqual(
    canonicalPage(edited),
  );
  expect(diffPages(page, page)).toEqual([]);
});

it("protects a section through the form diff and never copies the protection", () => {
  const edited: EditablePage = structuredClone(columns);
  edited.content.blocks[0].protected = true;
  edited.content.blocks[1].cells![0].blocks[0].protected = true;
  const commands = diffPages(columns, edited);
  expect(commands).toEqual([
    { op: "setProtected", target: "hero", protected: true },
    { op: "setProtected", target: "inside_a", protected: true },
  ]);
  expect(canonicalPage(applyCommands(columns, commands).page)).toEqual(
    canonicalPage(guarded),
  );
  const copied = applyCommand(guarded, {
    op: "duplicateSection",
    target: "hero",
    id: "hero_copy",
  });
  expect(copied.content.blocks.map((b) => b.protected)).toEqual([
    true,
    undefined,
    undefined,
    undefined,
  ]);
  expect(protection(guarded, "hero")).toBe("own");
  expect(protection(guarded, "inside_a")).toBe("own");
  expect(protection(guarded, "inside_b")).toBeUndefined();
  const wrapped = applyCommand(guarded, {
    op: "setProtected",
    target: "split",
    protected: true,
  });
  expect(protection(wrapped, "inside_b")).toBe("columns");
});

it("resolves breakpoint overrides and safe link targets", () => {
  const b = block("x", "text", {
    style: {
      base: { padding: 40, align: "start" },
      mobile: { align: "center" },
    },
  });
  expect(effectiveStyle(b, "mobile")).toEqual({ padding: 40, align: "center" });
  expect(effectiveStyle(b, "tablet")).toEqual({ padding: 40, align: "start" });
  expect(hasOverride(b, "mobile")).toBe(true);
  expect(hasOverride(b, "tablet")).toBe(false);
  expect(hasOverride(b)).toBe(true);
  expect(safeHref("/collection#new")).toBe(true);
  expect(safeHref("//evil")).toBe(false);
  expect(safeHref("https://a.example")).toBe(true);
  expect(safeHref("http://a.example")).toBe(false);
});
