/** Lazily loaded merchant category tree: one level per expanded category, paged, plus name search and drop placement for moves; never the whole tree. */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Category } from "./catalog-model";

/** A category of a bounded read, with its path from the top and its direct child count. */
export type TreeNode = Category & { path: string[]; childCount: number };

export type Level = {
  nodes: TreeNode[];
  next: string | null;
  loading: boolean;
};

/** The key of the top level in the level map. */
export const TOP = "";

export function categoryPath(
  query: Record<string, string>,
): `/api/merchant/categories?${string}` {
  return `/api/merchant/categories?${new URLSearchParams(query).toString()}`;
}

/** One row of the visible tree: a loaded category, or the "more" row of a paged level. */
export type TreeRow =
  | { kind: "node"; node: TreeNode; depth: number; expanded: boolean }
  | { kind: "more"; parent: string; depth: number; loading: boolean };

/** The visible rows of the loaded levels in tree order: children follow their expanded parent. */
export function visibleRows(
  levels: Record<string, Level>,
  expanded: Set<string>,
): TreeRow[] {
  const rows: TreeRow[] = [];
  const visit = (parent: string, depth: number) => {
    const level = levels[parent];
    if (!level || depth > 64) return;
    for (const node of level.nodes) {
      const open = expanded.has(node.id);
      rows.push({ kind: "node", node, depth, expanded: open });
      if (open) visit(node.id, depth + 1);
    }
    if (level.next || level.loading)
      rows.push({ kind: "more", parent, depth, loading: level.loading });
  };
  visit(TOP, 0);
  return rows;
}

/** Where a dragged category lands: inside the target, or next to it under the target's parent. */
export type Place = "before" | "inside" | "after";
/** The parent and position of a drop, or null when it would move a category into itself or its subtree. */
export function dropPlacement(
  dragged: TreeNode,
  target: TreeNode,
  place: Place,
): { parentId: string | null; position: number } | null {
  if (dragged.id === target.id || target.path.includes(dragged.id)) return null;
  if (place === "inside") return { parentId: target.id, position: 0 };
  return {
    parentId: target.parentId,
    position: Math.max(0, target.position + (place === "after" ? 1 : 0)),
  };
}

/** Before, inside or after the target row, from the pointer's height within it. */
export function placeAt(offset: number, height: number): Place {
  const share = height > 0 ? offset / height : 0.5;
  return share < 0.25 ? "before" : share > 0.75 ? "after" : "inside";
}

export function useCategoryTree(request: RequestFn) {
  const [levels, setLevels] = useState<Record<string, Level>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [error, setError] = useState("");
  const levelsRef = useRef(levels);
  levelsRef.current = levels;

  const load = useCallback(
    async (parent: string, after?: string) => {
      setLevels((all) => ({
        ...all,
        [parent]: {
          nodes: after ? (all[parent]?.nodes ?? []) : [],
          next: all[parent]?.next ?? null,
          loading: true,
        },
      }));
      try {
        const query: Record<string, string> = {
          parentId: parent,
          limit: "100",
        };
        if (after) query.after = after;
        const v = await request(categoryPath(query));
        setLevels((all) => ({
          ...all,
          [parent]: {
            nodes: [
              ...(after ? (all[parent]?.nodes ?? []) : []),
              ...(v.elements as TreeNode[]),
            ],
            next: v.nextCursor ?? null,
            loading: false,
          },
        }));
        setError("");
      } catch (e) {
        setError((e as Error).message);
        setLevels((all) => ({
          ...all,
          [parent]: {
            ...(all[parent] ?? { nodes: [], next: null }),
            loading: false,
          },
        }));
      }
    },
    [request],
  );

  useEffect(() => {
    void load(TOP);
  }, [load]);

  const toggle = (id: string) => {
    setExpanded((open) => {
      const next = new Set(open);
      if (next.has(id)) next.delete(id);
      else {
        next.add(id);
        if (!levelsRef.current[id]) void load(id);
      }
      return next;
    });
  };

  /** Reloads the levels a save changed (old and new parent), keeping other expanded levels. */
  const reload = (parents: (string | null | undefined)[]) => {
    for (const parent of new Set(parents.map((p) => p ?? TOP))) {
      if (parent === TOP || levelsRef.current[parent]) void load(parent);
    }
  };

  const rows = useMemo(() => visibleRows(levels, expanded), [levels, expanded]);

  /** Opens a category's level, for example after something was dropped inside it. */
  const expand = (id: string) => {
    setExpanded((open) => (open.has(id) ? open : new Set(open).add(id)));
    if (!levelsRef.current[id]) void load(id);
  };

  const more = (parent: string) => {
    const level = levels[parent];
    if (level?.next && !level.loading) void load(parent, level.next);
  };

  const top = levels[TOP];
  /** The top level is known, so a new category can take its place in it. */
  const ready = !!top && !top.loading && (!!top.nodes.length || !error);

  return { rows, toggle, expand, more, reload, error, ready };
}

/** Categories whose name contains `text` in any content language (at most 50), with their paths. */
export async function searchCategories(
  request: RequestFn,
  text: string,
): Promise<TreeNode[]> {
  const v = await request(categoryPath({ search: text, limit: "50" }));
  return v.elements as TreeNode[];
}

/** The chosen categories (at most 200), for example the ancestors on a path. */
export async function categoriesById(
  request: RequestFn,
  ids: string[],
): Promise<TreeNode[]> {
  if (!ids.length) return [];
  const v = await request(categoryPath({ ids: ids.join(",") }));
  return v.elements as TreeNode[];
}
