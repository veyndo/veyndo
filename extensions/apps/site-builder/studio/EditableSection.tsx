/** Preview-only controls decorate the actual storefront renderer (selection, toolbar, spacing handle, tracked-change and override badges); the published renderer has no editor UI. */
import { useEffect, useRef, type DragEvent, type ReactNode } from "react";
import type { Block, Page } from "../model";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { useDesignText } from "./design-i18n";
import { blockWord } from "../site-parts";
import { useInteractionText } from "./interaction-i18n";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useCanvasText } from "../../../../frontend/src/shared/canvas/canvas-i18n";
import { useBlocks } from "./useBlockEditing";
import CanvasToolbar, { SpacingHandle } from "./CanvasToolbar";
import { useCanvas } from "./canvas-context";
import { useCinematicLabel } from "../cinematic/cinematic-i18n";
import { useWysiwygText } from "./wysiwyg-i18n";
import { uploadPageImage } from "./usePageMedia";
import { sectionStyle } from "../section-style";
import { hasOverride, type Parent } from "../commands";
export function DropPosition({ at, parent }: { at: number; parent?: Parent }) {
  const editing = useBlocks(),
    t = useInteractionText();
  if (!editing?.enabled) return null;
  const here =
    editing.target === at &&
    (editing.targetParent?.section ?? "") === (parent?.section ?? "") &&
    (editing.targetParent?.cell ?? "") === (parent?.cell ?? "");
  return (
    <div
      className={`designer-drop-position ${editing.dragging ? "accepting" : ""} ${here ? "active" : ""}`}
      data-drop-position={parent ? undefined : at}
      data-drop-cell={
        parent ? `${parent.section}:${parent.cell}:${at}` : undefined
      }
      onDragOver={(e) => editing.over(e, at, parent)}
      onDrop={(e) => editing.drop(e, at, parent)}
    >
      <span>{t("dropHere")}</span>
    </div>
  );
}
/** The end of a column: a drop zone, and a hint when the column is still empty. */
export function CellEnd({ parent, count }: { parent: Parent; count: number }) {
  const x = useWysiwygText();
  return (
    <>
      <DropPosition at={count} parent={parent} />
      {!count && <p className="designer-empty-cell">{x("emptyCell")}</p>}
    </>
  );
}
export default function EditableSection({
  block,
  index,
  count,
  selected,
  children,
  parent,
}: {
  /** The column this section sits in, if any. */
  parent?: Parent;
  block: Block;
  index: number;
  count: number;
  selected: boolean;
  children: ReactNode;
}) {
  const c = useCanvasText(),
    canvas = useCanvas(),
    x = useWysiwygText();
  const { language, mainLocale } = useContentLanguage();
  const cine = useCinematicLabel();
  const editing = useBlocks(),
    t = useDesignText(),
    i = useInteractionText();
  const tools = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (selected && !editing?.dragging)
      tools.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [selected, editing?.dragging]);
  if (!editing?.enabled) return children;
  const label =
    cine(block.part, (m) => contentText(m, language, mainLocale)) ||
    contentText(block.text, language, mainLocale) ||
    (block.kind === "columns" ? x("columnsKind") : t(blockWord(block)));
  const boundary = (e: DragEvent) =>
    index +
    (e.clientY >
    e.currentTarget.getBoundingClientRect().top +
      e.currentTarget.getBoundingClientRect().height / 2
      ? 1
      : 0);
  const look = sectionStyle(block);
  const acceptsFiles =
    !!canvas?.writable && (block.kind === "hero" || block.kind === "image");
  const dropFile = async (file: File) => {
    if (!canvas) return;
    const result = await uploadPageImage(canvas.request, file);
    if ("problem" in result)
      canvas.announce(
        result.problem === "failed" ? x("uploadFailed") : x("uploadRules"),
      );
    else if (
      canvas.d.dispatch([
        { op: "setImage", target: block.id, image: result.url },
      ])
    )
      canvas.announce(x("uploaded", { name: result.filename }));
  };
  const pending =
    canvas?.d.pendingChanges.filter((t) => t.target === block.id) ?? [];
  const inSelection = canvas?.d.selection.includes(block.id) ?? false;
  const breakpoint = canvas?.breakpoint ?? "base";
  const hidden = !!look.layout[`data-hidden-${breakpoint[0]}`];
  const findings = canvas?.shopper.counts[block.id] ?? 0;
  return (
    <div
      data-in-cell={parent ? parent.cell : undefined}
      data-cine-scrub={
        canvas?.scrub?.id === block.id ? canvas.scrub.value : undefined
      }
      className={`designer-editable-section ${selected ? "selected" : ""}${inSelection && !selected ? " in-selection" : ""}${pending.length ? " is-tracked" : ""}`}
      data-editor-block={block.id}
      style={look.layoutStyle}
      {...look.layout}
    >
      {block.kind === "global" && (
        <span className="designer-badge is-global">
          {x("globalBadge", {
            // Saved pages plus the open draft as it is now.
            count: [
              ...(canvas?.pages.filter((p) => p.id !== canvas.d.draft?.id) ??
                []),
              ...(canvas?.d.draft ? [canvas.d.draft] : []),
            ].filter((p) =>
              p.content.blocks.some(
                (b) => b.kind === "global" && b.global === block.global,
              ),
            ).length,
          })}
        </span>
      )}
      {(pending.length > 0 || hasOverride(block) || hidden || findings > 0) && (
        <div
          className="designer-section-badges"
          aria-hidden={selected || undefined}
        >
          {findings > 0 && (
            <span
              className="designer-badge is-finding"
              title={x("shopperFinding")}
            >
              <Icon name="people" size={12} />
              {x("shopperBadge", { count: findings })}
            </span>
          )}
          {pending.length > 0 && (
            <span className="designer-badge is-agent">
              <Icon name="spark" size={12} />
              {x("agentChange")}
            </span>
          )}
          {breakpoint !== "base" && hasOverride(block, breakpoint) && (
            <span className="designer-badge is-override">
              {x("override", { viewport: x(breakpoint) })}
            </span>
          )}
          {hidden && (
            <span className="designer-badge">
              {x("hiddenOn", { viewport: x(breakpoint) })}
            </span>
          )}
        </div>
      )}
      <DropPosition at={index} parent={parent} />
      <div
        ref={tools}
        className="designer-section-tools"
        role="group"
        aria-label={`${i("controls")}: ${label}`}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.stopPropagation()}
      >
        <button
          type="button"
          className="designer-drag-handle"
          {...editing.pointer(block, true)}
          draggable
          aria-label={i("dragElement")}
          title={i("dragElement")}
          onDragStart={(e) => editing.begin(e, block, true)}
          onDragEnd={editing.cancel}
        >
          <svg
            width="18"
            height="18"
            viewBox="0 0 18 18"
            aria-hidden="true"
            fill="currentColor"
          >
            <path d="M5 3h2v2H5zm6 0h2v2h-2zM5 8h2v2H5zm6 0h2v2h-2zM5 13h2v2H5zm6 0h2v2h-2z" />
          </svg>
        </button>
        <span>{label}</span>
        <button
          type="button"
          disabled={index === 0}
          aria-label={t("up")}
          title={t("up")}
          onClick={() => editing.move(block.id, -1)}
        >
          ↑
        </button>
        <button
          type="button"
          disabled={index === count - 1}
          aria-label={t("down")}
          title={t("down")}
          onClick={() => editing.move(block.id, 1)}
        >
          ↓
        </button>
        <button
          type="button"
          disabled={count >= 24 || block.kind === "native"}
          aria-label={c("duplicate")}
          title={c("duplicate")}
          onClick={() => editing.duplicate(block.id)}
        >
          <Icon name="copy" size={16} />
        </button>
        <button
          type="button"
          className="designer-remove-element"
          disabled={block.kind === "native"}
          aria-label={i("removeElement")}
          title={i("removeElement")}
          onClick={() => editing.remove(block.id)}
        >
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            aria-hidden="true"
          >
            <path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 10v7M14 10v7" />
          </svg>
        </button>
      </div>
      {selected && <CanvasToolbar block={block} />}
      <div
        onDragOver={(e) => {
          // Image files dropped on an image section become its image.
          if (acceptsFiles && e.dataTransfer.types.includes("Files")) {
            e.preventDefault();
            return;
          }
          editing.over(e, boundary(e), parent);
        }}
        onDrop={(e) => {
          if (acceptsFiles && e.dataTransfer.files.length) {
            e.preventDefault();
            e.stopPropagation();
            void dropFile(e.dataTransfer.files[0]);
            return;
          }
          editing.drop(e, boundary(e), parent);
        }}
      >
        {children}
      </div>
      {selected && <SpacingHandle block={block} />}
    </div>
  );
}

export function PlacementStatus({ page }: { page?: Page }) {
  const editing = useBlocks(),
    i = useInteractionText(),
    t = useDesignText(),
    { language, mainLocale } = useContentLanguage();
  if (!editing?.dragging || editing.target === null) return null;
  const next = page?.content.blocks[editing.target];
  return (
    <span className="designer-placement-status" role="status">
      {i("dropHere")} ·{" "}
      {next
        ? `${i("before")} ${contentText(next.text, language, mainLocale) || t(blockWord(next))}`
        : i("atEnd")}
    </span>
  );
}
