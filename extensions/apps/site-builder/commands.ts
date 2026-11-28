/** One typed edit-command model: canvas gestures, shortcuts, the designer agent and external agents change a page only through these commands. `commands.rs` enforces the same rules on the server; `tests/command-fixtures.json` keeps both identical. */
import type { RichBlock } from "../../../frontend/src/shared/content/RichDescription";
import type { FormField } from "../../../frontend/src/shared/apps/form-contract";
import type { LocalizedText } from "../../../frontend/src/shared/i18n/content-language";
import type {
  Block,
  Breakpoint,
  Chrome,
  NavItem,
  PageFields,
  SectionStyle,
  SiteLink,
  Theme,
} from "./model";

export type ThemeToken =
  | "accent"
  | "background"
  | "foreground"
  | "font"
  | "radius"
  | "spacing"
  | "columns"
  | "motion"
  | "brand";
export const themeTokens: ThemeToken[] = [
  "accent",
  "background",
  "foreground",
  "font",
  "radius",
  "spacing",
  "columns",
  "motion",
  "brand",
];
export type PageMetaField =
  "slug" | "kind" | "status" | "starts_at" | "author" | "category";

/** Every change the designer can make. Each command names one stable target and has an exact inverse. */
export type Command =
  | { op: "insertSection"; at: number; block: Block }
  | { op: "moveSection"; target: string; to: number }
  | { op: "removeSection"; target: string }
  | { op: "duplicateSection"; target: string; id: string }
  | { op: "setText"; target: string; language: string; value: string | null }
  | {
      op: "setRichText";
      target: string;
      language: string;
      value: RichBlock[] | null;
    }
  | { op: "setImage"; target: string; image: string }
  | { op: "setAlt"; target: string; language: string; value: string | null }
  | {
      op: "setCaption";
      target: string;
      language: string;
      value: string | null;
    }
  | {
      op: "setStyle";
      target: string;
      breakpoint: Breakpoint;
      style: SectionStyle | null;
    }
  | {
      op: "setProducts";
      target: string;
      mode: "all" | "selected" | null;
      products: string[];
    }
  | { op: "setLink"; target: string; link: SiteLink | null }
  | { op: "setPart"; target: string; config: Record<string, unknown> }
  | { op: "setFields"; target: string; fields: FormField[] }
  | {
      op: "setChrome";
      part: "announcement" | "footer";
      language: string;
      value: string | null;
    }
  | { op: "setNavigation"; items: NavItem[] }
  | {
      op: "setTheme";
      token: ThemeToken;
      value: string | number | Record<string, unknown> | null;
    }
  | {
      op: "setPageText";
      field: "title" | "description";
      language: string;
      value: string | null;
    }
  | { op: "setPageMeta"; field: PageMetaField; value: string | null };
export type CommandOp = Command["op"];
export const commandOps: CommandOp[] = [
  "insertSection",
  "moveSection",
  "removeSection",
  "duplicateSection",
  "setText",
  "setRichText",
  "setImage",
  "setAlt",
  "setCaption",
  "setStyle",
  "setProducts",
  "setLink",
  "setPart",
  "setFields",
  "setChrome",
  "setNavigation",
  "setTheme",
  "setPageText",
  "setPageMeta",
];
/** Structural commands change which sections exist or their order. */
export const structural = (c: Command) =>
  c.op === "insertSection" ||
  c.op === "moveSection" ||
  c.op === "removeSection" ||
  c.op === "duplicateSection";

export type CommandErrorCode =
  | "unknownCommand"
  | "unknownTarget"
  | "outOfRange"
  | "nativeSection"
  | "pageFull"
  | "invalidId"
  | "duplicateId"
  | "invalidLanguage"
  | "invalidValue"
  | "wrongKind"
  | "homeOnly";
/** A refused command: a stable code and the bounded field it concerns, never the untrusted value. */
export class CommandError extends Error {
  constructor(
    readonly code: CommandErrorCode,
    readonly field: string,
  ) {
    super(`${code}: ${field}`);
  }
}
/** What a command is checked against besides the page: the shop's enabled content languages. */
export type CommandLimits = { languages?: string[] };
export type EditablePage = PageFields & { id?: string; revision?: number };

export const maxBlocks = 24;
const identifier = /^[a-z][a-z0-9_]{0,31}$/;
const slugPattern = /^[a-z0-9-]{1,100}$/;
/** Reusable section pages have slugs starting with `global-`. */
export const globalSlug = /^global-[a-z0-9-]{1,93}$/;
const color = /^#[0-9a-fA-F]{6}$/;
const localeKey = /^[a-z]{2,3}(-[A-Za-z0-9]{2,8}){0,2}$/;
const bytes = (s: string) => new TextEncoder().encode(s).length;
const fail = (code: CommandErrorCode, field: string): never => {
  throw new CommandError(code, field);
};

/** The stable id of what a command changes: a section id, `chrome.*`, `theme.*` or `page.*`. */
export function commandTarget(c: Command): string {
  switch (c.op) {
    case "insertSection":
      return c.block.id;
    case "duplicateSection":
      return c.id;
    case "setChrome":
      return `chrome.${c.part}`;
    case "setNavigation":
      return "chrome.navigation";
    case "setTheme":
      return `theme.${c.token}`;
    case "setPageText":
    case "setPageMeta":
      return `page.${c.field}`;
    default:
      return c.target;
  }
}

export function safeImage(s: string) {
  if (s.startsWith("/store-api/")) return !/[\\\r\n]/.test(s);
  // Bundled public demo media served by the shop itself.
  if (s.startsWith("/media/demo/"))
    return !s.includes("..") && !/[\\\s\u0000-\u001f]/.test(s);
  try {
    const u = new URL(s);
    return u.protocol === "https:" && !u.username && !u.password;
  } catch {
    return false;
  }
}
/** Same-origin paths and HTTPS URLs; no scripts, credentials or protocol-relative hosts. */
export function safeHref(s: string) {
  if (s.startsWith("/"))
    return !s.startsWith("//") && !/[\\\s\u0000-\u001f]/.test(s);
  return safeImage(s) && !s.startsWith("/");
}
function language(value: string, limits: CommandLimits, field = "language") {
  if (!localeKey.test(value)) fail("invalidLanguage", field);
  if (
    limits.languages &&
    !limits.languages.some((l) => l === value || l.split("-")[0] === value)
  )
    fail("invalidLanguage", field);
}
function text(value: string | null, limit: number, field = "value") {
  if (value !== null && (typeof value !== "string" || bytes(value) > limit))
    fail("invalidValue", field);
}
function localized(map: LocalizedText | undefined, limit: number, f: string) {
  if (map === undefined) return;
  if (typeof map !== "object" || map === null || Array.isArray(map))
    fail("invalidValue", f);
  const entries = Object.entries(map);
  if (entries.length > 100) fail("invalidValue", f);
  for (const [k, v] of entries) {
    if (!localeKey.test(k)) fail("invalidLanguage", f);
    if (v != null) text(v, limit, f);
  }
}
export function validLink(link: SiteLink, field = "link") {
  if (
    !link ||
    typeof link !== "object" ||
    Object.keys(link).some((k) => !["kind", "target", "label"].includes(k))
  )
    fail("invalidValue", field);
  if (!["product", "page", "category", "url"].includes(link.kind))
    fail("invalidValue", `${field}.kind`);
  if (
    typeof link.target !== "string" ||
    !link.target ||
    bytes(link.target) > 200 ||
    (link.kind === "url" && !safeHref(link.target)) ||
    (link.kind === "page" && !slugPattern.test(link.target))
  )
    fail("invalidValue", `${field}.target`);
  localized(link.label, 100, `${field}.label`);
}
export function validStyle(style: SectionStyle, field = "style") {
  if (!style || typeof style !== "object" || Array.isArray(style))
    fail("invalidValue", field);
  for (const [k, v] of Object.entries(style)) {
    const ok =
      k === "padding"
        ? Number.isInteger(v) && (v as number) >= 0 && (v as number) <= 160
        : k === "columns"
          ? Number.isInteger(v) && (v as number) >= 1 && (v as number) <= 4
          : k === "align"
            ? ["start", "center", "end"].includes(v as string)
            : k === "width"
              ? ["full", "half", "third", "two-thirds"].includes(v as string)
              : k === "tone"
                ? ["default", "muted", "accent", "inverted"].includes(
                    v as string,
                  )
                : k === "hidden"
                  ? typeof v === "boolean"
                  : k === "focalX" || k === "focalY"
                    ? Number.isInteger(v) &&
                      (v as number) >= 0 &&
                      (v as number) <= 100
                    : k === "ratio"
                      ? [
                          "auto",
                          "square",
                          "portrait",
                          "landscape",
                          "wide",
                        ].includes(v as string)
                      : k === "motion"
                        ? ["none", "fade", "rise", "zoom"].includes(v as string)
                        : false;
    if (!ok) fail("invalidValue", `${field}.${k}`);
  }
}
function themeValue(token: ThemeToken, value: unknown) {
  if (value === null) return;
  const ok =
    token === "accent" || token === "background" || token === "foreground"
      ? typeof value === "string" && color.test(value)
      : token === "font"
        ? ["sans", "serif", "mono"].includes(value as string)
        : token === "radius"
          ? Number.isInteger(value) &&
            (value as number) >= 0 &&
            (value as number) <= 32
          : token === "spacing"
            ? Number.isInteger(value) &&
              (value as number) >= 12 &&
              (value as number) <= 96
            : token === "columns"
              ? Number.isInteger(value) &&
                (value as number) >= 1 &&
                (value as number) <= 4
              : token === "motion"
                ? ["off", "subtle", "expressive"].includes(value as string)
                : typeof value === "object" && !Array.isArray(value);
  if (!ok) fail("invalidValue", "value");
}

const clone = <T>(v: T): T => structuredClone(v);
/** A section from any writer gets the complete shape the renderer reads (as the server's page contract does). */
export function sectionShape(block: Block): Block {
  return {
    ...block,
    text: block.text ?? {},
    rich: block.rich ?? null,
    image: block.image ?? "",
    products: block.products ?? [],
    fields: block.fields ?? [],
  };
}
/** Sets or removes one language of a localized map; an emptied map disappears. */
function withLanguage<T>(
  map: Record<string, T | null | undefined> | null | undefined,
  key: string,
  value: T | null,
): Record<string, T> | undefined {
  const next = { ...(map ?? {}) } as Record<string, T>;
  if (value === null) delete next[key];
  else next[key] = value;
  return Object.keys(next).length ? next : undefined;
}
function setOptional<T extends object, K extends keyof T>(
  object: T,
  key: K,
  value: T[K] | undefined,
): T {
  const next = { ...object };
  if (value === undefined) delete next[key];
  else next[key] = value;
  return next;
}

/** Applies one validated command; the input page is never mutated. */
export function applyCommand<P extends EditablePage>(
  page: P,
  c: Command,
  limits: CommandLimits = {},
): P {
  const blocks = page.content.blocks;
  if (!c || typeof c !== "object" || !commandOps.includes(c.op))
    fail("unknownCommand", "op");
  const find = (id: string) => {
    const index = blocks.findIndex((b) => b.id === id);
    if (index < 0) fail("unknownTarget", "target");
    return index;
  };
  const replace = (index: number, block: Block): P => ({
    ...page,
    content: {
      ...page.content,
      blocks: blocks.map((b, i) => (i === index ? block : b)),
    },
  });
  const editable = (index: number) => {
    if (blocks[index].kind === "native") fail("nativeSection", "target");
    return blocks[index];
  };
  const home = () => {
    if (page.slug !== "home") fail("homeOnly", "page");
  };
  const chrome = (next: Chrome): P => {
    const empty = !Object.keys(next).length;
    return {
      ...page,
      theme: setOptional(page.theme, "chrome", empty ? undefined : next),
    };
  };
  switch (c.op) {
    case "insertSection": {
      if (!Number.isInteger(c.at) || c.at < 0 || c.at > blocks.length)
        fail("outOfRange", "at");
      if (blocks.length >= maxBlocks) fail("pageFull", "content.blocks");
      if (!c.block || typeof c.block !== "object")
        fail("invalidValue", "block");
      if (!identifier.test(c.block.id)) fail("invalidId", "block.id");
      if (blocks.some((b) => b.id === c.block.id))
        fail("duplicateId", "block.id");
      if (c.block.kind === "native") fail("nativeSection", "block.kind");
      if (
        (c.block.kind === "global") !== (typeof c.block.global === "string") ||
        (c.block.global !== undefined && !globalSlug.test(c.block.global))
      )
        fail("invalidValue", "block.global");
      const next = [...blocks];
      next.splice(c.at, 0, sectionShape(clone(c.block)));
      return { ...page, content: { ...page.content, blocks: next } };
    }
    case "moveSection": {
      const from = find(c.target);
      if (!Number.isInteger(c.to) || c.to < 0 || c.to >= blocks.length)
        fail("outOfRange", "to");
      const next = [...blocks];
      next.splice(c.to, 0, next.splice(from, 1)[0]);
      return { ...page, content: { ...page.content, blocks: next } };
    }
    case "removeSection": {
      const index = find(c.target);
      editable(index);
      return {
        ...page,
        content: {
          ...page.content,
          blocks: blocks.filter((_, i) => i !== index),
        },
      };
    }
    case "duplicateSection": {
      const index = find(c.target);
      const block = editable(index);
      if (blocks.length >= maxBlocks) fail("pageFull", "content.blocks");
      if (!identifier.test(c.id)) fail("invalidId", "id");
      if (blocks.some((b) => b.id === c.id)) fail("duplicateId", "id");
      const next = [...blocks];
      next.splice(index + 1, 0, { ...clone(block), id: c.id });
      return { ...page, content: { ...page.content, blocks: next } };
    }
    case "setText": {
      const index = find(c.target);
      language(c.language, limits);
      text(c.value, 2000);
      return replace(index, {
        ...blocks[index],
        text: withLanguage(blocks[index].text, c.language, c.value) ?? {},
      });
    }
    case "setRichText": {
      const index = find(c.target);
      const block = editable(index);
      language(c.language, limits);
      if (c.value !== null && (!Array.isArray(c.value) || c.value.length > 40))
        fail("invalidValue", "value");
      return replace(index, {
        ...block,
        rich:
          withLanguage(block.rich, c.language, c.value && clone(c.value)) ??
          null,
      });
    }
    case "setImage": {
      const index = find(c.target);
      const block = editable(index);
      if (typeof c.image !== "string" || (c.image && !safeImage(c.image)))
        fail("invalidValue", "image");
      return replace(index, { ...block, image: c.image });
    }
    case "setAlt":
    case "setCaption": {
      const index = find(c.target);
      const block = editable(index);
      language(c.language, limits);
      text(c.value, c.op === "setAlt" ? 400 : 600);
      const key = c.op === "setAlt" ? "imageAlt" : "caption";
      return replace(
        index,
        setOptional(block, key, withLanguage(block[key], c.language, c.value)),
      );
    }
    case "setStyle": {
      const index = find(c.target);
      const block = editable(index);
      if (!["base", "tablet", "mobile"].includes(c.breakpoint))
        fail("invalidValue", "breakpoint");
      if (c.style !== null) validStyle(c.style);
      const value =
        c.style && Object.keys(c.style).length ? clone(c.style) : null;
      return replace(
        index,
        setOptional(
          block,
          "style",
          withLanguage(block.style, c.breakpoint, value),
        ),
      );
    }
    case "setProducts": {
      const index = find(c.target);
      const block = editable(index);
      if (c.mode !== null && !["all", "selected"].includes(c.mode))
        fail("invalidValue", "mode");
      if (
        !Array.isArray(c.products) ||
        c.products.length > 24 ||
        c.products.some((p) => typeof p !== "string" || !p || bytes(p) > 100)
      )
        fail("invalidValue", "products");
      return replace(index, {
        ...setOptional(block, "productMode", c.mode ?? undefined),
        products: [...c.products],
      });
    }
    case "setLink": {
      const index = find(c.target);
      const block = editable(index);
      if (c.link !== null) validLink(c.link);
      return replace(
        index,
        setOptional(block, "link", c.link ? clone(c.link) : undefined),
      );
    }
    case "setPart": {
      const index = find(c.target);
      const block = editable(index);
      if (block.kind !== "part" || !block.part) fail("wrongKind", "target");
      if (!c.config || typeof c.config !== "object" || Array.isArray(c.config))
        fail("invalidValue", "config");
      return replace(index, {
        ...block,
        part: { ...block.part!, config: clone(c.config) },
      });
    }
    case "setFields": {
      const index = find(c.target);
      const block = editable(index);
      if (block.kind !== "form") fail("wrongKind", "target");
      if (!Array.isArray(c.fields) || c.fields.length > 12)
        fail("invalidValue", "fields");
      return replace(index, { ...block, fields: clone(c.fields) });
    }
    case "setChrome": {
      home();
      if (!["announcement", "footer"].includes(c.part))
        fail("invalidValue", "part");
      language(c.language, limits);
      text(c.value, 300);
      const current = page.theme.chrome ?? {};
      return chrome(
        setOptional(
          current,
          c.part,
          withLanguage(current[c.part], c.language, c.value),
        ),
      );
    }
    case "setNavigation": {
      home();
      if (!Array.isArray(c.items) || c.items.length > 12)
        fail("invalidValue", "items");
      const ids = new Set<string>();
      c.items.forEach((item, i) => {
        if (!item || !identifier.test(item.id) || ids.has(item.id))
          fail("invalidId", `items[${i}].id`);
        ids.add(item.id);
        localized(item.label, 100, `items[${i}].label`);
        validLink(item.link, `items[${i}].link`);
      });
      return chrome(
        setOptional(
          page.theme.chrome ?? {},
          "navigation",
          c.items.length ? clone(c.items) : undefined,
        ),
      );
    }
    case "setTheme": {
      if (!themeTokens.includes(c.token)) fail("invalidValue", "token");
      themeValue(c.token, c.value);
      if (c.token === "brand" && c.value !== null) home();
      return {
        ...page,
        theme: setOptional(
          page.theme,
          c.token,
          (c.value === null ? undefined : clone(c.value)) as Theme[ThemeToken],
        ),
      };
    }
    case "setPageText": {
      language(c.language, limits);
      if (c.field === "title") {
        text(c.value, 200);
        return {
          ...page,
          title: withLanguage(page.title, c.language, c.value) ?? {},
        };
      }
      if (c.field !== "description") fail("invalidValue", "field");
      text(c.value, 400);
      const description = withLanguage(
        page.seo?.description,
        c.language,
        c.value,
      );
      return { ...page, seo: description ? { description } : null };
    }
    case "setPageMeta": {
      const v = c.value;
      const ok =
        c.field === "slug"
          ? typeof v === "string" && slugPattern.test(v)
          : c.field === "kind"
            ? ["page", "landing", "blog", "article", "form"].includes(v ?? "")
            : c.field === "status"
              ? ["draft", "published", "archived"].includes(v ?? "")
              : c.field === "starts_at"
                ? v === null ||
                  (typeof v === "string" &&
                    !Number.isNaN(Date.parse(v)) &&
                    v.length <= 40)
                : c.field === "author" || c.field === "category"
                  ? v === null || (typeof v === "string" && bytes(v) <= 100)
                  : fail("invalidValue", "field");
      if (!ok) fail("invalidValue", "value");
      return { ...page, [c.field]: v };
    }
  }
}

/** The command that exactly undoes `c` on the page it was applied to. */
export function inverseOf(page: EditablePage, c: Command): Command {
  const blocks = page.content.blocks;
  const block = (id: string) => blocks.find((b) => b.id === id)!;
  switch (c.op) {
    case "insertSection":
      return { op: "removeSection", target: c.block.id };
    case "duplicateSection":
      return { op: "removeSection", target: c.id };
    case "removeSection":
      return {
        op: "insertSection",
        at: blocks.findIndex((b) => b.id === c.target),
        block: clone(block(c.target)),
      };
    case "moveSection":
      return {
        op: "moveSection",
        target: c.target,
        to: blocks.findIndex((b) => b.id === c.target),
      };
    case "setText":
      return { ...c, value: block(c.target).text[c.language] ?? null };
    case "setRichText":
      return {
        ...c,
        value: clone(block(c.target).rich?.[c.language] ?? null),
      };
    case "setImage":
      return { ...c, image: block(c.target).image };
    case "setAlt":
      return { ...c, value: block(c.target).imageAlt?.[c.language] ?? null };
    case "setCaption":
      return { ...c, value: block(c.target).caption?.[c.language] ?? null };
    case "setStyle":
      return {
        ...c,
        style: clone(block(c.target).style?.[c.breakpoint] ?? null),
      };
    case "setProducts": {
      const b = block(c.target);
      return { ...c, mode: b.productMode ?? null, products: [...b.products] };
    }
    case "setLink":
      return { ...c, link: clone(block(c.target).link ?? null) };
    case "setPart":
      return { ...c, config: clone(block(c.target).part!.config) };
    case "setFields":
      return { ...c, fields: clone(block(c.target).fields) };
    case "setChrome":
      return {
        ...c,
        value: page.theme.chrome?.[c.part]?.[c.language] ?? null,
      };
    case "setNavigation":
      return { ...c, items: clone(page.theme.chrome?.navigation ?? []) };
    case "setTheme":
      return {
        ...c,
        value: clone((page.theme[c.token] ?? null) as never),
      };
    case "setPageText":
      return {
        ...c,
        value:
          (c.field === "title"
            ? page.title[c.language]
            : page.seo?.description?.[c.language]) ?? null,
      };
    case "setPageMeta":
      return { ...c, value: (page[c.field] as string | null) ?? null };
  }
}

/** Applies commands in order; on the first refusal nothing changes. `inverses` undo all of them in order. */
export function applyCommands<P extends EditablePage>(
  page: P,
  commands: Command[],
  limits: CommandLimits = {},
): { page: P; inverses: Command[] } {
  let current = page;
  const inverses: Command[] = [];
  commands.forEach((c, index) => {
    try {
      const next = applyCommand(current, c, limits);
      inverses.unshift(inverseOf(current, c));
      current = next;
    } catch (error) {
      if (error instanceof CommandError) throw Object.assign(error, { index });
      throw error;
    }
  });
  return { page: current, inverses };
}

/** Whether a section has a style override for a breakpoint other than base. */
export function hasOverride(block: Block, breakpoint?: Breakpoint) {
  return breakpoint && breakpoint !== "base"
    ? !!block.style?.[breakpoint]
    : !!(block.style?.tablet || block.style?.mobile);
}
/** The effective style of a section at a breakpoint: base, then tablet, then mobile. */
export function effectiveStyle(
  block: Block,
  breakpoint: Breakpoint,
): SectionStyle {
  return {
    ...block.style?.base,
    ...(breakpoint !== "base" ? block.style?.tablet : undefined),
    ...(breakpoint === "mobile" ? block.style?.mobile : undefined),
  };
}
export function newSectionId() {
  return `block_${crypto.randomUUID().replaceAll("-", "").slice(0, 16)}`;
}
