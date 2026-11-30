/** Lazily loaded merchant category tree: one level per expanded category, paged, plus name search; never the whole tree. */
import { useCallback, useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Category } from "./catalog-model";

/** A category of a bounded read, with its path from the top and its direct child count. */
export type TreeNode = Category & { path: string[]; childCount: number };

type Level = { nodes: TreeNode[]; next: string | null; loading: boolean };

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

  const more = (parent: string) => {
    const level = levels[parent];
    if (level?.next && !level.loading) void load(parent, level.next);
  };

  return { rows, toggle, more, reload, error };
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
