/** More section options: entrance motion, reusable (global) sections and applying a section's style to all pages, each as typed commands. */
import { useState } from "react";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import {
  newPage,
  type Block,
  type Breakpoint,
  type Page,
  type SectionStyle,
} from "../model";
import { newSectionId, type Command } from "../commands";
import { isGlobal } from "../Renderer";
import { layoutKind } from "../commerce-layout";
import { useCanvas } from "./canvas-context";
import { useDesignText } from "./design-i18n";
import { blockWord } from "../site-parts";
import { useWysiwygText } from "./wysiwyg-i18n";

const motions = ["none", "fade", "rise", "zoom", "blur", "slide"] as const;
const motionWord = {
  none: "motionNone",
  fade: "motionFade",
  rise: "motionRise",
  zoom: "motionZoom",
  blur: "motionBlur",
  slide: "motionSlide",
} as const;
const breakpoints: Breakpoint[] = ["base", "tablet", "mobile"];

/** A `global-…` slug from a section label. */
export function globalSlugFor(label: string) {
  const base = label
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
  return `global-${base || "section"}-${crypto.randomUUID().slice(0, 4)}`;
}
/** The commands that give every same-kind section of a page exactly this section's per-viewport style. */
export function styleCommands(source: Block, page: Page): Command[] {
  return page.content.blocks
    .filter((b) => b.kind === source.kind && b.kind !== "native")
    .flatMap((b) =>
      breakpoints
        .filter(
          (bp) =>
            JSON.stringify(b.style?.[bp] ?? null) !==
            JSON.stringify(source.style?.[bp] ?? null),
        )
        .map(
          (bp) =>
            ({
              op: "setStyle",
              target: b.id,
              breakpoint: bp,
              style: source.style?.[bp] ?? null,
            }) as Command,
        ),
    );
}

export default function SectionPanel({
  block,
  onClose,
}: {
  block: Block;
  onClose: () => void;
}) {
  const canvas = useCanvas()!,
    w = useWysiwygText(),
    t = useDesignText(),
    { language, mainLocale } = useContentLanguage();
  const { d } = canvas;
  const [busy, setBusy] = useState(false),
    [message, setMessage] = useState(""),
    [confirm, setConfirm] = useState(false);
  const page = d.draft!;
  const label =
    contentText(block.text, language, mainLocale) || t(blockWord(block));
  const shared =
    block.kind === "global"
      ? canvas.pages.find((p) => p.slug === block.global)
      : undefined;
  const others = canvas.pages.filter(
    (p) => p.id !== page.id && p.revision > 0 && !isGlobal(p) && !layoutKind(p),
  );
  const work = others
    .map((p) => ({ page: p, commands: styleCommands(block, p) }))
    .filter((x) => x.commands.length);
  const sections = work.reduce(
    (n, x) =>
      n + new Set(x.commands.map((c) => (c as { target: string }).target)).size,
    0,
  );
  const index = page.content.blocks.findIndex((b) => b.id === block.id);
  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    try {
      await task();
    } catch (e) {
      d.setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const makeGlobal = () =>
    run(async () => {
      const slug = globalSlugFor(label);
      const draft = {
        ...newPage(page.channel, mainLocale, label, "page"),
        slug,
        status: "published" as const,
      };
      draft.content.blocks = [structuredClone(block)];
      await d.createPage(draft);
      const instance: Block = {
        id: newSectionId(),
        kind: "global",
        global: slug,
        text: block.text,
        rich: null,
        image: "",
        products: [],
        fields: [],
      };
      if (block.style) instance.style = structuredClone(block.style);
      if (
        d.dispatch([
          { op: "removeSection", target: block.id },
          { op: "insertSection", at: index, block: instance },
        ])
      ) {
        d.setSelected(instance.id);
        canvas.announce(w("globalMade"));
        onClose();
      }
    });
  const detach = () => {
    if (!shared) return;
    const copies = shared.content.blocks
      .filter((b) => b.kind !== "global" && b.kind !== "native")
      .map((b) => ({ ...structuredClone(b), id: newSectionId() }));
    if (
      d.dispatch([
        { op: "removeSection", target: block.id },
        ...copies.map(
          (b, i) =>
            ({ op: "insertSection", at: index + i, block: b }) as Command,
        ),
      ])
    )
      onClose();
  };
  const motion = block.style?.base?.motion ?? "rise";
  return (
    <div className="designer-toolbar-panel" role="group" aria-label={w("more")}>
      <label>
        {w("motion")}
        <select
          value={motion}
          onChange={(e) => {
            const value = e.target.value as SectionStyle["motion"];
            const base: Record<string, unknown> = {
              ...block.style?.base,
              motion: value === "rise" ? undefined : value,
            };
            for (const k of Object.keys(base))
              if (base[k] === undefined) delete base[k];
            d.dispatch([
              {
                op: "setStyle",
                target: block.id,
                breakpoint: "base",
                style: Object.keys(base).length ? (base as SectionStyle) : null,
              },
            ]);
          }}
        >
          {motions.map((m) => (
            <option key={m} value={m}>
              {w(motionWord[m])}
            </option>
          ))}
        </select>
      </label>
      {block.kind === "global" ? (
        <div className="designer-toolbar-actions">
          {shared && (
            <button type="button" onClick={() => canvas.openPage(shared)}>
              {w("editGlobal")}
            </button>
          )}
          <button type="button" disabled={!shared} onClick={detach}>
            {w("detach")}
          </button>
        </div>
      ) : (
        block.kind !== "native" &&
        block.kind !== "form" && (
          <div className="designer-toolbar-actions">
            <button
              type="button"
              disabled={busy || isGlobal(page)}
              onClick={() => void makeGlobal()}
            >
              {w("makeGlobal")}
            </button>
          </div>
        )
      )}
      {!confirm ? (
        <div className="designer-toolbar-actions">
          <button
            type="button"
            disabled={busy}
            onClick={() => setConfirm(true)}
          >
            {w("styleToAll")}
          </button>
        </div>
      ) : work.length ? (
        <>
          <p>{w("styleToAllHint", { count: sections, pages: work.length })}</p>
          <div className="designer-toolbar-actions">
            <button type="button" onClick={() => setConfirm(false)}>
              {w("cancel")}
            </button>
            <button
              type="button"
              className="is-primary"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  await d.applyElsewhere(work);
                  setMessage(w("styleApplied", { pages: work.length }));
                  setConfirm(false);
                })
              }
            >
              {w("applyToPages", { pages: work.length })}
            </button>
          </div>
        </>
      ) : (
        <p>{w("noMatchingSections")}</p>
      )}
      {message && <p role="status">{message}</p>}
    </div>
  );
}
