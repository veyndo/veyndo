/** Outline of the open page synced with the canvas: header, sections and footer; select, multi-select, reorder by drag or keyboard, with override, visibility, protection and tracked-change markers. */
import { useRef, useState, type KeyboardEvent } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import type { Block } from "../model";
import {
  effectiveStyle,
  flatten,
  hasOverride,
  protection,
  type Parent,
} from "../commands";
import ProtectionToggle from "./ProtectionToggle";
import { useDesignText } from "./design-i18n";
import { blockWord } from "../site-parts";
import { useCanvas } from "./canvas-context";
import { useBlocks } from "./useBlockEditing";
import { useCinematicLabel } from "../cinematic/cinematic-i18n";
import { useWysiwygText } from "./wysiwyg-i18n";

type Row = {
  id: string;
  label: string;
  block?: Block;
  /** For sections inside columns: the column and position. */
  parent?: Parent;
  index?: number;
};

export default function LayersPanel() {
  const canvas = useCanvas(),
    editing = useBlocks(),
    w = useWysiwygText(),
    t = useDesignText(),
    { language, mainLocale } = useContentLanguage();
  const cine = useCinematicLabel();
  const list = useRef<HTMLUListElement>(null);
  const [dragged, setDragged] = useState<string>();
  if (!canvas?.d.draft) return null;
  const { d, breakpoint } = canvas;
  const page = d.draft!;
  const home = page.slug === "home";
  const rows: Row[] = [
    ...(home
      ? [
          { id: "chrome.announcement", label: w("announcement") },
          { id: "chrome.navigation", label: w("navigation") },
        ]
      : []),
    ...flatten(page).map(({ block, parent, index }) => {
      const name =
        cine(block.part, (m) => contentText(m, language, mainLocale)) ||
        contentText(block.text, language, mainLocale) ||
        (block.kind === "columns" ? w("columnsKind") : t(blockWord(block)));
      const column = parent
        ? page.content.blocks
            .find((b) => b.id === parent.section)!
            .cells!.findIndex((c) => c.id === parent.cell) + 1
        : 0;
      return {
        id: block.id,
        block,
        parent,
        index,
        label: parent ? w("inColumn", { n: column, name }) : name,
      };
    }),
    ...(home ? [{ id: "chrome.footer", label: w("footer") }] : []),
  ];
  const select = (id: string, additive: boolean) => {
    if (additive && !id.startsWith("chrome."))
      d.setSelection(
        d.selection.includes(id)
          ? d.selection.filter((s) => s !== id)
          : [...d.selection.filter((s) => !s.startsWith("chrome.")), id],
      );
    else d.setSelected(id);
  };
  const focusRow = (index: number) =>
    list.current
      ?.querySelectorAll<HTMLElement>("[role=option]")
      [Math.max(0, Math.min(rows.length - 1, index))]?.focus();
  const key = (e: KeyboardEvent, row: Row, index: number) => {
    // Handled here; the page-wide shortcuts must not act on the same key again.
    if (
      ["ArrowUp", "ArrowDown", "Enter", " ", "Delete", "Backspace"].includes(
        e.key,
      )
    )
      e.stopPropagation();
    if (
      e.altKey &&
      (e.key === "ArrowUp" || e.key === "ArrowDown") &&
      row.block
    ) {
      e.preventDefault();
      editing?.move(row.id, e.key === "ArrowUp" ? -1 : 1);
      requestAnimationFrame(() =>
        focusRow(index + (e.key === "ArrowUp" ? -1 : 1)),
      );
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      focusRow(index + (e.key === "ArrowUp" ? -1 : 1));
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      select(row.id, e.shiftKey || e.metaKey || e.ctrlKey);
    } else if ((e.key === "Delete" || e.key === "Backspace") && row.block) {
      e.preventDefault();
      editing?.remove(d.selection.includes(row.id) ? undefined : row.id);
    }
  };
  return (
    <div className="designer-layers">
      <div className="designer-panel-heading">
        <Icon name="layers" />
        <div>
          <h2>{w("layers")}</h2>
          <p>{w("layersHint")}</p>
        </div>
      </div>
      <ProtectionToggle d={d} disabled={!canvas.writable} />
      <ul
        ref={list}
        role="listbox"
        aria-label={w("layers")}
        aria-multiselectable="true"
        className="designer-layer-list"
      >
        {rows.map((row, index) => {
          const block = row.block;
          const pending = d.pendingChanges.filter(
            (c) => c.target === row.id,
          ).length;
          const hidden = block && effectiveStyle(block, breakpoint).hidden;
          const chosen = d.selection.includes(row.id);
          return (
            <li
              key={row.id}
              role="option"
              tabIndex={chosen || (!d.selection.length && index === 0) ? 0 : -1}
              aria-selected={chosen}
              className={`designer-layer${row.parent ? " is-nested" : ""}${row.id.startsWith("chrome.") ? " is-chrome" : ""}${dragged === row.id ? " is-dragged" : ""}${hidden ? " is-hidden" : ""}`}
              draggable={!!block && canvas.writable}
              onDragStart={(e) => {
                setDragged(row.id);
                e.dataTransfer.effectAllowed = "move";
                e.dataTransfer.setData("text/plain", row.id);
              }}
              onDragEnd={() => setDragged(undefined)}
              onDragOver={(e) => {
                if (dragged && block) e.preventDefault();
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (!dragged || !block || dragged === row.id) return;
                d.dispatch([
                  row.parent
                    ? {
                        op: "moveSection",
                        target: dragged,
                        to: row.index!,
                        parent: row.parent,
                      }
                    : {
                        op: "moveSection",
                        target: dragged,
                        to: page.content.blocks.findIndex(
                          (b) => b.id === row.id,
                        ),
                        parent: null,
                      },
                ]);
                setDragged(undefined);
              }}
              onClick={(e) =>
                select(row.id, e.shiftKey || e.metaKey || e.ctrlKey)
              }
              onKeyDown={(e) => key(e, row, index)}
            >
              <Icon
                name={
                  row.id.startsWith("chrome.")
                    ? "frame"
                    : block?.kind === "products"
                      ? "box"
                      : block?.kind === "image"
                        ? "image"
                        : block?.kind === "form"
                          ? "form"
                          : block?.kind === "app"
                            ? "layers"
                            : "text"
                }
                size={15}
              />
              <span className="designer-layer-label">{row.label}</span>
              {block && hasOverride(block) && (
                <span
                  className="designer-layer-mark is-override"
                  title={w("overrides")}
                  aria-label={w("overrides")}
                >
                  ◐
                </span>
              )}
              {hidden && (
                <span
                  className="designer-layer-mark"
                  title={w("hiddenOn", { viewport: w(breakpoint) })}
                  aria-label={w("hiddenOn", { viewport: w(breakpoint) })}
                >
                  <Icon name="eye" size={12} />
                </span>
              )}
              {block && protection(page, block.id) && (
                <span
                  className="designer-layer-mark is-protected"
                  title={w("protected")}
                  aria-label={w("protected")}
                >
                  <Icon name="lock" size={12} />
                </span>
              )}
              {pending > 0 && (
                <span
                  className="designer-layer-mark is-agent"
                  title={w("agentChange")}
                  aria-label={w("agentChange")}
                >
                  <Icon name="spark" size={12} />
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
