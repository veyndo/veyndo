/** Turns any editor form change into the typed commands that produce it, so inspector controls use the same command path as canvas gestures and the agent. */
import type { Block, Breakpoint, PageFields, Theme } from "./model";
import { breakpoints } from "./model";
import {
  themeTokens,
  type Command,
  type EditablePage,
  type PageMetaField,
} from "./commands";

const same = (a: unknown, b: unknown) =>
  JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const keys = (...maps: (object | null | undefined)[]) => [
  ...new Set(maps.flatMap((m) => Object.keys(m ?? {}))),
];
/** A section can be edited in place when its kind and app/part identity stay the same. */
const sameIdentity = (a: Block, b: Block) =>
  a.kind === b.kind &&
  same(a.extension, b.extension) &&
  a.part?.id === b.part?.id &&
  a.part?.version === b.part?.version &&
  a.global === b.global &&
  // Columns keep their identity while the same sections stay in the same columns.
  same(
    a.cells?.map((c) => [c.id, c.blocks.map((x) => x.id)]),
    b.cells?.map((c) => [c.id, c.blocks.map((x) => x.id)]),
  );

function blockChanges(before: Block, after: Block): Command[] {
  const target = after.id,
    out: Command[] = [];
  for (const language of keys(before.text, after.text))
    if (!same(before.text[language], after.text[language]))
      out.push({
        op: "setText",
        target,
        language,
        value: after.text[language] ?? null,
      });
  if (!!before.protected !== !!after.protected)
    out.push({ op: "setProtected", target, protected: !!after.protected });
  if (after.kind === "native") return out;
  for (const language of keys(before.rich, after.rich))
    if (!same(before.rich?.[language], after.rich?.[language]))
      out.push({
        op: "setRichText",
        target,
        language,
        value: after.rich?.[language] ?? null,
      });
  if ((before.image ?? "") !== (after.image ?? ""))
    out.push({ op: "setImage", target, image: after.image ?? "" });
  for (const [op, key] of [
    ["setAlt", "imageAlt"],
    ["setCaption", "caption"],
  ] as const)
    for (const language of keys(before[key], after[key]))
      if (!same(before[key]?.[language], after[key]?.[language]))
        out.push({
          op,
          target,
          language,
          value: after[key]?.[language] ?? null,
        });
  for (const breakpoint of breakpoints as Breakpoint[])
    if (!same(before.style?.[breakpoint], after.style?.[breakpoint]))
      out.push({
        op: "setStyle",
        target,
        breakpoint,
        style: after.style?.[breakpoint] ?? null,
      });
  if (
    (before.productMode ?? null) !== (after.productMode ?? null) ||
    !same(before.products, after.products)
  )
    out.push({
      op: "setProducts",
      target,
      mode: after.productMode ?? null,
      products: after.products ?? [],
    });
  if (!same(before.link, after.link))
    out.push({ op: "setLink", target, link: after.link ?? null });
  if (after.part && !same(before.part?.config, after.part.config))
    out.push({ op: "setPart", target, config: after.part.config });
  if (after.kind === "form" && !same(before.fields, after.fields))
    out.push({ op: "setFields", target, fields: after.fields });
  (after.cells ?? []).forEach((cell, c) => {
    const old = before.cells![c];
    for (const breakpoint of breakpoints as Breakpoint[])
      if (
        (old.span?.[breakpoint] ?? null) !== (cell.span?.[breakpoint] ?? null)
      )
        out.push({
          op: "setCellSpan",
          target,
          cell: cell.id,
          breakpoint,
          span: cell.span?.[breakpoint] ?? null,
        });
    cell.blocks.forEach((inner, i) =>
      out.push(...blockChanges(old.blocks[i], inner)),
    );
  });
  return out;
}

function themeChanges(before: Theme, after: Theme): Command[] {
  const out: Command[] = [];
  for (const token of themeTokens)
    if (!same(before[token], after[token]))
      out.push({
        op: "setTheme",
        token,
        value: (after[token] ?? null) as never,
      });
  const a = before.chrome ?? {},
    b = after.chrome ?? {};
  for (const part of ["announcement", "footer"] as const)
    for (const language of keys(a[part], b[part]))
      if (!same(a[part]?.[language], b[part]?.[language]))
        out.push({
          op: "setChrome",
          part,
          language,
          value: b[part]?.[language] ?? null,
        });
  if (!same(a.navigation ?? [], b.navigation ?? []))
    out.push({ op: "setNavigation", items: b.navigation ?? [] });
  return out;
}

/** The commands that turn `before` into `after`; applying them reproduces `after` field for field. */
export function diffPages(
  before: EditablePage,
  after: EditablePage | PageFields,
): Command[] {
  const out: Command[] = [];
  const next = new Map(after.content.blocks.map((b) => [b.id, b]));
  // Sections whose kind or app identity changed are replaced, not edited.
  const kept = before.content.blocks.filter((b) => {
    const target = next.get(b.id);
    return target && sameIdentity(b, target);
  });
  for (const b of before.content.blocks)
    if (!kept.includes(b)) out.push({ op: "removeSection", target: b.id });
  const order = kept.map((b) => b.id);
  after.content.blocks.forEach((block, at) => {
    const from = order.indexOf(block.id);
    if (from < 0) {
      out.push({ op: "insertSection", at, block });
      order.splice(at, 0, block.id);
    } else if (from !== at) {
      out.push({ op: "moveSection", target: block.id, to: at });
      order.splice(at, 0, order.splice(from, 1)[0]);
    }
  });
  for (const b of kept) out.push(...blockChanges(b, next.get(b.id)!));
  out.push(...themeChanges(before.theme ?? {}, after.theme ?? {}));
  for (const language of keys(before.title, after.title))
    if (!same(before.title[language], after.title[language]))
      out.push({
        op: "setPageText",
        field: "title",
        language,
        value: after.title[language] ?? null,
      });
  const da = before.seo?.description,
    db = after.seo?.description;
  for (const language of keys(da, db))
    if (!same(da?.[language], db?.[language]))
      out.push({
        op: "setPageText",
        field: "description",
        language,
        value: db?.[language] ?? null,
      });
  for (const field of [
    "slug",
    "kind",
    "status",
    "starts_at",
    "author",
    "category",
  ] as PageMetaField[])
    if ((before[field] ?? null) !== (after[field] ?? null))
      out.push({
        op: "setPageMeta",
        field,
        value: (after[field] as string | null) ?? null,
      });
  return out;
}

/** A canonical form for comparisons: empty localized maps, null and missing optional fields are equal. */
export function canonicalPage(page: EditablePage | PageFields) {
  const drop = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.map(drop);
    if (v && typeof v === "object") {
      const entries = Object.entries(v)
        .map(([k, x]) => [k, drop(x)] as const)
        .filter(
          ([, x]) =>
            x !== undefined &&
            x !== null &&
            !(
              typeof x === "object" &&
              !Array.isArray(x) &&
              !Object.keys(x).length
            ),
        )
        .sort(([a], [b]) => a.localeCompare(b));
      return Object.fromEntries(entries);
    }
    return v;
  };
  return drop(page);
}
