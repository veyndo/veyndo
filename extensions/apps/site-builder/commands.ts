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
import { sceneBounds } from "./model";
import { isCinematic, parseCinematic } from "./cinematic/elements";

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
/** A column inside a `columns` section; omitted means the page's top level. */
export type Parent = { section: string; cell: string };
export type NestCell = {
  id: string;
  span?: Partial<Record<Breakpoint, number>>;
  members: string[];
};
export type Command =
  | { op: "insertSection"; at: number; block: Block; parent?: Parent | null }
  | { op: "moveSection"; target: string; to: number; parent?: Parent | null }
  | { op: "nestSections"; block: Block; cells: NestCell[] }
  | { op: "unnestSection"; target: string }
  | {
      op: "setCellSpan";
      target: string;
      cell: string;
      breakpoint: Breakpoint;
      span: number | null;
    }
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
  /** People only; the server refuses it from models and external agents. */
  | { op: "setProtected"; target: string; protected: boolean }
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
  "nestSections",
  "unnestSection",
  "setCellSpan",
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
  "setProtected",
  "setChrome",
  "setNavigation",
  "setTheme",
  "setPageText",
  "setPageMeta",
];
/** Structural commands change which sections exist or their order. */
export const structural = (c: Command) =>
  c.op === "nestSections" ||
  c.op === "unnestSection" ||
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
/** Sections on a page including those inside columns. */
export const maxTotalBlocks = 48;
/** Kinds that cannot sit inside a column. */
const notNested = ["native", "columns", "form"];

/** Where a section is: its list (top level or a column) and position. */
export type Located = { block: Block; index: number; parent?: Parent };
/** Every section of a page, top level first then each column in order. */
export function flatten(page: { content: { blocks: Block[] } }): Located[] {
  const out: Located[] = [];
  page.content.blocks.forEach((block, index) => {
    out.push({ block, index });
    for (const cell of block.cells ?? [])
      cell.blocks.forEach((inner: Block, i: number) =>
        out.push({
          block: inner,
          index: i,
          parent: { section: block.id, cell: cell.id },
        }),
      );
  });
  return out;
}
export const locate = (page: { content: { blocks: Block[] } }, id: string) =>
  flatten(page).find((l) => l.block.id === id);
/** The list a parent names inside a (mutable) page copy. */
function listOf(page: EditablePage, parent?: Parent | null): Block[] {
  if (!parent) return page.content.blocks;
  if (!parent || typeof parent !== "object") fail("invalidValue", "parent");
  const section = page.content.blocks.find((b) => b.id === parent.section);
  const cell = section?.cells?.find((c) => c.id === parent.cell);
  if (!section || section.kind !== "columns" || !cell)
    fail("unknownTarget", "parent");
  return cell!.blocks;
}
/** How a section is protected from machine-written changes: itself, through its column section, or not. */
export function protection(
  page: { content: { blocks: Block[] } },
  id: string,
): "own" | "columns" | undefined {
  const where = locate(page, id);
  if (where?.block.protected) return "own";
  return where?.parent &&
    page.content.blocks.find((b) => b.id === where.parent!.section)?.protected
    ? "columns"
    : undefined;
}
/** A copy of a section is a new section: protection stays with the original. */
export function unprotected(block: Block): Block {
  const { protected: _, ...copy } = block;
  return copy.cells
    ? {
        ...copy,
        cells: copy.cells.map((c) => ({
          ...c,
          blocks: c.blocks.map(unprotected),
        })),
      }
    : copy;
}
function validSpan(span: unknown, field: string) {
  if (span === undefined) return;
  if (!span || typeof span !== "object" || Array.isArray(span))
    fail("invalidValue", field);
  for (const [k, v] of Object.entries(span as object))
    if (
      !["base", "tablet", "mobile"].includes(k) ||
      !Number.isInteger(v) ||
      (v as number) < 1 ||
      (v as number) > 6
    )
      fail("invalidValue", field);
}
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
    case "nestSections":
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
/** A scroll scene: start < end within 0–100 and bounded from/to frames (no other keys). */
export function validScene(v: unknown): boolean {
  if (!v || typeof v !== "object" || Array.isArray(v)) return false;
  const s = v as Record<string, unknown>;
  const pct = (n: unknown) =>
    Number.isInteger(n) && (n as number) >= 0 && (n as number) <= 100;
  const frame = (f: unknown) =>
    !!f &&
    typeof f === "object" &&
    !Array.isArray(f) &&
    Object.entries(f as Record<string, unknown>).every(([k, n]) => {
      const b = sceneBounds[k as keyof typeof sceneBounds];
      return (
        !!b &&
        Number.isInteger(n) &&
        (n as number) >= b[0] &&
        (n as number) <= b[1]
      );
    });
  return (
    Object.keys(s).every((k) => ["start", "end", "from", "to"].includes(k)) &&
    pct(s.start) &&
    pct(s.end) &&
    (s.start as number) < (s.end as number) &&
    frame(s.from) &&
    frame(s.to)
  );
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
                        ? [
                            "none",
                            "fade",
                            "rise",
                            "zoom",
                            "blur",
                            "slide",
                          ].includes(v as string)
                        : k === "scroll"
                          ? v === null || validScene(v)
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
    ...(block.cells
      ? {
          cells: block.cells.map((cell) => ({
            ...cell,
            blocks: (cell.blocks ?? []).map(sectionShape),
          })),
        }
      : {}),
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
  if (!c || typeof c !== "object" || !commandOps.includes(c.op))
    fail("unknownCommand", "op");
  const top = page.content.blocks;
  const flat = flatten(page);
  // Section edits reach sections inside columns as well; `blocks[i]` is the i-th located section.
  const blocks = flat.map((l) => l.block);
  const find = (id: string) => {
    const index = flat.findIndex((l) => l.block.id === id);
    if (index < 0) fail("unknownTarget", "target");
    return index;
  };
  const replace = (index: number, block: Block): P => {
    const next = clone(page);
    const where = flat[index];
    listOf(next, where.parent)[where.index] = block;
    return next;
  };
  const editable = (index: number) => {
    if (blocks[index].kind === "native") fail("nativeSection", "target");
    return blocks[index];
  };
  const admit = (block: Block, field: string, parent?: Parent | null) => {
    if (!block || typeof block !== "object") fail("invalidValue", field);
    if (!identifier.test(block.id)) fail("invalidId", `${field}.id`);
    if (flat.some((l) => l.block.id === block.id))
      fail("duplicateId", `${field}.id`);
    if (block.kind === "native") fail("nativeSection", `${field}.kind`);
    // A cinematic element is checked when it is placed, so one bad element never sinks a whole plan.
    if (
      block.kind === "part" &&
      isCinematic(block.part?.id) &&
      !parseCinematic(block.part!.id, block.part!.config).ok
    )
      fail("invalidValue", `${field}.part`);
    if (parent && notNested.includes(block.kind))
      fail("wrongKind", `${field}.kind`);
    if (
      (block.kind === "global") !== (typeof block.global === "string") ||
      (block.global !== undefined && !globalSlug.test(block.global))
    )
      fail("invalidValue", `${field}.global`);
    if ((block.kind === "columns") !== Array.isArray(block.cells))
      fail("invalidValue", `${field}.cells`);
    if (block.kind === "columns") {
      if (block.cells!.length < 1 || block.cells!.length > 6)
        fail("invalidValue", `${field}.cells`);
      const cells = new Set<string>();
      const inner = new Set<string>();
      for (const cell of block.cells!) {
        if (!identifier.test(cell.id) || cells.has(cell.id))
          fail("invalidId", `${field}.cells`);
        cells.add(cell.id);
        validSpan(cell.span, `${field}.cells.span`);
        for (const b of cell.blocks ?? []) {
          if (
            !identifier.test(b.id) ||
            inner.has(b.id) ||
            b.id === block.id ||
            flat.some((l) => l.block.id === b.id)
          )
            fail("duplicateId", `${field}.cells.blocks`);
          if (notNested.includes(b.kind)) fail("wrongKind", `${field}.cells`);
          inner.add(b.id);
        }
      }
    }
  };
  const total = (adding: number) => {
    if (flat.length + adding > maxTotalBlocks)
      fail("pageFull", "content.blocks");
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
      const next = clone(page);
      const list = listOf(next, c.parent);
      if (!Number.isInteger(c.at) || c.at < 0 || c.at > list.length)
        fail("outOfRange", "at");
      if (!c.parent && top.length >= maxBlocks)
        fail("pageFull", "content.blocks");
      admit(c.block, "block", c.parent);
      total(
        1 +
          (c.block.cells ?? []).reduce(
            (n, x) => n + (x.blocks ?? []).length,
            0,
          ),
      );
      list.splice(c.at, 0, sectionShape(clone(c.block)));
      return next;
    }
    case "moveSection": {
      const where = flat[find(c.target)];
      const next = clone(page);
      const from = listOf(next, where.parent);
      const to = listOf(next, c.parent);
      const same = from === to;
      const moved = from[where.index];
      if (c.parent && notNested.includes(moved.kind))
        fail("wrongKind", "target");
      if (!c.parent && !same && top.length >= maxBlocks)
        fail("pageFull", "content.blocks");
      const limit = same ? from.length - 1 : to.length;
      if (!Number.isInteger(c.to) || c.to < 0 || c.to > limit)
        fail("outOfRange", "to");
      from.splice(where.index, 1);
      to.splice(c.to, 0, moved);
      return next;
    }
    case "removeSection": {
      const index = find(c.target);
      editable(index);
      const next = clone(page);
      listOf(next, flat[index].parent).splice(flat[index].index, 1);
      return next;
    }
    case "duplicateSection": {
      const index = find(c.target);
      const block = editable(index);
      if (block.kind === "columns") fail("wrongKind", "target");
      const where = flat[index];
      if (!where.parent && top.length >= maxBlocks)
        fail("pageFull", "content.blocks");
      total(1);
      if (!identifier.test(c.id)) fail("invalidId", "id");
      if (flat.some((l) => l.block.id === c.id)) fail("duplicateId", "id");
      const next = clone(page);
      listOf(next, where.parent).splice(where.index + 1, 0, {
        ...unprotected(clone(block)),
        id: c.id,
      });
      return next;
    }
    case "nestSections": {
      if (!c.block || c.block.kind !== "columns")
        fail("wrongKind", "block.kind");
      if (!Array.isArray(c.cells) || c.cells.length < 1 || c.cells.length > 6)
        fail("invalidValue", "cells");
      const members = c.cells.flatMap((x) =>
        Array.isArray(x?.members) ? x.members : fail("invalidValue", "cells"),
      );
      const positions = members.map((id) => top.findIndex((b) => b.id === id));
      // Members are one contiguous run of top-level sections, in column order.
      if (
        !members.length ||
        positions.some((p, i) => p < 0 || (i > 0 && p !== positions[i - 1] + 1))
      )
        fail("invalidValue", "cells.members");
      if (
        members.some((id) =>
          notNested.includes(top.find((b) => b.id === id)!.kind),
        )
      )
        fail("wrongKind", "cells.members");
      const shell: Block = {
        ...clone(c.block),
        cells: c.cells.map((x) => ({
          id: x.id,
          ...(x.span ? { span: clone(x.span) } : {}),
          blocks: [],
        })),
      };
      admit(shell, "block");
      const next = clone(page);
      const taken = next.content.blocks.splice(positions[0], members.length);
      shell.cells!.forEach((cell, i) => {
        cell.blocks = c.cells[i].members.map((id) =>
          taken.find((b) => b.id === id)!,
        );
      });
      next.content.blocks.splice(positions[0], 0, sectionShape(shell));
      return next;
    }
    case "unnestSection": {
      const at = top.findIndex((b) => b.id === c.target);
      if (at < 0) fail("unknownTarget", "target");
      if (top[at].kind !== "columns") fail("wrongKind", "target");
      const inner = (top[at].cells ?? []).flatMap((x) => x.blocks);
      if (top.length - 1 + inner.length > maxBlocks)
        fail("pageFull", "content.blocks");
      const next = clone(page);
      next.content.blocks.splice(at, 1, ...clone(inner));
      return next;
    }
    case "setCellSpan": {
      const index = find(c.target);
      const block = blocks[index];
      if (block.kind !== "columns") fail("wrongKind", "target");
      const cell = block.cells!.findIndex((x) => x.id === c.cell);
      if (cell < 0) fail("unknownTarget", "cell");
      if (!["base", "tablet", "mobile"].includes(c.breakpoint))
        fail("invalidValue", "breakpoint");
      if (c.span !== null) validSpan({ [c.breakpoint]: c.span }, "span");
      const next = clone(page);
      const target = listOf(next, flat[index].parent)[flat[index].index].cells![
        cell
      ];
      const span = withLanguage(target.span, c.breakpoint, c.span);
      if (span) target.span = span;
      else delete target.span;
      return next;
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
      if (
        isCinematic(block.part!.id) &&
        !parseCinematic(block.part!.id, c.config).ok
      )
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
    case "setProtected": {
      const index = find(c.target);
      if (typeof c.protected !== "boolean") fail("invalidValue", "protected");
      const { protected: _, ...block } = flat[index].block;
      return replace(
        index,
        c.protected ? { ...block, protected: true } : block,
      );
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
  const block = (id: string) => locate(page, id)!.block;
  const parentOf = (id: string) => locate(page, id)!.parent ?? null;
  switch (c.op) {
    case "insertSection":
      return { op: "removeSection", target: c.block.id };
    case "duplicateSection":
      return { op: "removeSection", target: c.id };
    case "nestSections":
      return { op: "unnestSection", target: c.block.id };
    case "unnestSection": {
      const { cells, ...shell } = clone(block(c.target));
      return {
        op: "nestSections",
        block: shell as Block,
        cells: (cells ?? []).map((x) => ({
          id: x.id,
          ...(x.span ? { span: x.span } : {}),
          members: x.blocks.map((b: Block) => b.id),
        })),
      };
    }
    case "setCellSpan":
      return {
        ...c,
        span:
          block(c.target).cells?.find((x) => x.id === c.cell)?.span?.[
            c.breakpoint
          ] ?? null,
      };
    case "removeSection": {
      const where = locate(page, c.target)!;
      return {
        op: "insertSection",
        at: where.index,
        block: clone(where.block),
        ...(where.parent ? { parent: where.parent } : {}),
      };
    }
    case "moveSection": {
      const where = locate(page, c.target)!;
      return {
        op: "moveSection",
        target: c.target,
        to: where.index,
        ...(where.parent || c.parent ? { parent: parentOf(c.target) } : {}),
      };
    }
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
    case "setProtected":
      return { ...c, protected: !!block(c.target).protected };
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
