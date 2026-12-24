/** Windowed category tree rows: only the rows in view are rendered, so tens of thousands of loaded categories stay responsive; rows can be dragged before, into or after another category. */
import { useRef, useState, type DragEvent } from "react";
import { IconButton } from "../../../../../frontend/src/kit/ui";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import { useCatalogText } from "../../../../../frontend/src/shared/i18n/catalog-i18n";
import {
  dropPlacement,
  placeAt,
  type Place,
  type TreeNode,
  type TreeRow,
} from "./useCategoryTree";

/** Height of one tree row in pixels; the window arithmetic depends on it. */
export const ROW = 44;
/** Rows rendered above and below the visible window. */
const OVERSCAN = 12;
/** Height assumed before layout (and in tests without layout). */
const FALLBACK_VIEW = 560;

/** Window and row geometry follow ROW, so they live here and not in a stylesheet. */
const windowStyle = {
  position: "relative",
  height: `min(70vh, ${FALLBACK_VIEW}px)`,
  overflowY: "auto",
  contain: "strict",
} as const;
const rowStyle = {
  position: "absolute",
  insetInline: 0,
  display: "flex",
  alignItems: "center",
  gap: 4,
  height: ROW,
} as const;
/** The drop marker: a frame for "inside", a line above or below for "before"/"after". */
const dropStyle = {
  inside: { outline: "2px solid var(--catalog-blue)", borderRadius: 8 },
  before: { boxShadow: "inset 0 2px 0 var(--catalog-blue)" },
  after: { boxShadow: "inset 0 -2px 0 var(--catalog-blue)" },
} as const;

/** The first and last row index to render for a scroll position. */
export function windowOf(scrollTop: number, view: number, count: number) {
  const first = Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN);
  const last = Math.min(
    count,
    Math.ceil((scrollTop + (view || FALLBACK_VIEW)) / ROW) + OVERSCAN,
  );
  return { first, last };
}

export default function CategoryTreeList({
  rows,
  selectedId,
  canWrite,
  name,
  onToggle,
  onOpen,
  onMore,
  onMove,
}: {
  rows: TreeRow[];
  selectedId?: string;
  canWrite: boolean;
  name: (node: TreeNode) => string;
  onToggle: (id: string) => void;
  onOpen: (node: TreeNode) => void;
  onMore: (parent: string) => void;
  onMove: (node: TreeNode, target: TreeNode, place: Place) => void;
}) {
  const { c } = useCatalogText();
  const box = useRef<HTMLDivElement>(null);
  const dragged = useRef<TreeNode | null>(null);
  const [scroll, setScroll] = useState(0),
    [over, setOver] = useState<{ id: string; place: Place } | null>(null);
  const { first, last } = windowOf(
    scroll,
    box.current?.clientHeight ?? 0,
    rows.length,
  );
  const target = (e: DragEvent<HTMLElement>, node: TreeNode) => {
    const from = dragged.current;
    if (!from) return null;
    const rect = e.currentTarget.getBoundingClientRect();
    const place = placeAt(e.clientY - rect.top, rect.height || ROW);
    return dropPlacement(from, node, place) ? place : null;
  };
  return (
    <div
      ref={box}
      style={windowStyle}
      role="tree"
      aria-label={c("categories")}
      onScroll={(e) => setScroll(e.currentTarget.scrollTop)}
    >
      <div style={{ height: rows.length * ROW, position: "relative" }}>
        {rows.slice(first, last).map((row, i) => {
          const top = (first + i) * ROW;
          if (row.kind === "more")
            return (
              <button
                className="catalog-tree-node"
                key={"more:" + row.parent}
                disabled={row.loading}
                style={{
                  ...rowStyle,
                  top,
                  paddingInlineStart: `${16 + row.depth * 18}px`,
                }}
                onClick={() => onMore(row.parent)}
              >
                <span>{row.loading ? "…" : c("moreCategories")}</span>
              </button>
            );
          const node = row.node;
          const drop = over?.id === node.id ? over.place : undefined;
          return (
            <div
              key={node.id}
              role="treeitem"
              aria-level={row.depth + 1}
              aria-expanded={node.childCount ? row.expanded : undefined}
              aria-selected={selectedId === node.id}
              data-drop={drop}
              data-category={node.id}
              draggable={canWrite}
              style={{
                ...rowStyle,
                ...(drop ? dropStyle[drop] : undefined),
                top,
                paddingInlineStart: `${row.depth * 18}px`,
                cursor: canWrite ? "grab" : undefined,
              }}
              onDragStart={(e) => {
                dragged.current = node;
                e.dataTransfer.effectAllowed = "move";
                e.dataTransfer.setData("text/plain", node.id);
              }}
              onDragEnd={() => {
                dragged.current = null;
                setOver(null);
              }}
              onDragOver={(e) => {
                const place = target(e, node);
                if (!place) return;
                e.preventDefault();
                e.dataTransfer.dropEffect = "move";
                if (over?.id !== node.id || over.place !== place)
                  setOver({ id: node.id, place });
              }}
              onDragLeave={() => {
                if (over?.id === node.id) setOver(null);
              }}
              onDrop={(e) => {
                const place = target(e, node);
                const from = dragged.current;
                e.preventDefault();
                dragged.current = null;
                setOver(null);
                if (place && from) onMove(from, node, place);
              }}
            >
              <IconButton
                size="sm"
                tone="ghost"
                icon={
                  <span
                    style={{
                      display: "grid",
                      transform: `rotate(${row.expanded ? -90 : 180}deg)`,
                    }}
                  >
                    <Icon name="chevron-left" size={18} />
                  </span>
                }
                label={c(row.expanded ? "collapseCategory" : "expandCategory")}
                aria-expanded={row.expanded}
                disabled={node.childCount === 0}
                // A leaf keeps the toggle's room so names stay aligned.
                style={
                  node.childCount === 0 ? { visibility: "hidden" } : undefined
                }
                onClick={() => onToggle(node.id)}
              />
              <button
                className="catalog-tree-node"
                style={{ paddingBlock: 8 }}
                aria-pressed={selectedId === node.id}
                onClick={() => onOpen(node)}
              >
                <span>▱ {name(node)}</span>
                <small>{c(node.data.active ? "active" : "inactive")}</small>
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
