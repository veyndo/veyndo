/** Places the steps of a flow along its branches: each step below the one before it, "no" to the right of everything "yes" leads to. A line that passes a step runs through a free column. */
import type { FlowNode, Pipeline } from "./pipeline-types";

export type FlowEdge = {
  from: string;
  to: string;
  branch: "yes" | "no" | "next";
  /** The columns the line uses in the rows between its two steps. */
  through: { column: number; row: number }[];
};
export type FlowLayout = {
  places: Map<string, { column: number; row: number }>;
  edges: FlowEdge[];
  columns: number;
  rows: number;
};
type Way = { to: string; branch: FlowEdge["branch"] };

export function flowLayout({ entry, nodes }: Pipeline): FlowLayout {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const ways = (node: FlowNode): Way[] =>
    (node.kind === "condition"
      ? [
          { to: node.on_true, branch: "yes" as const },
          { to: node.on_false, branch: "no" as const },
        ]
      : "next" in node
        ? [{ to: node.next, branch: "next" as const }]
        : []
    ).filter((way): way is Way => !!way.to && byId.has(way.to));

  // Row of a step: the longest way that leads to it. A way back to an earlier step does not count.
  const rowOf = new Map<string, number>();
  const back = new Set<string>();
  const order: string[] = [];
  const state = new Map<string, "open" | "done">();
  const visit = (id: string) => {
    state.set(id, "open");
    for (const { to } of ways(byId.get(id)!)) {
      if (state.get(to) === "open") back.add(`${id}>${to}`);
      else if (!state.has(to)) visit(to);
    }
    state.set(id, "done");
    order.unshift(id);
  };
  const roots: string[] = [];
  const start = (id: string) => {
    if (state.has(id)) return;
    roots.push(id);
    visit(id);
  };
  if (byId.has(entry)) start(entry);
  // Steps nothing leads to begin a part of their own.
  const targets = new Set(nodes.flatMap((node) => ways(node).map((w) => w.to)));
  for (const node of nodes) if (!targets.has(node.id)) start(node.id);
  for (const node of nodes) start(node.id);
  for (const id of order) {
    const row = rowOf.get(id) ?? 0;
    rowOf.set(id, row);
    for (const { to } of ways(byId.get(id)!))
      if (!back.has(`${id}>${to}`))
        rowOf.set(to, Math.max(rowOf.get(to) ?? 0, row + 1));
  }

  const places: FlowLayout["places"] = new Map();
  const edges: FlowEdge[] = [];
  let columns = 0;
  /** Places a step and what follows it; answers the last column this part uses. */
  const place = (id: string, column: number): number => {
    const row = rowOf.get(id)!;
    places.set(id, { column, row });
    let last = column;
    ways(byId.get(id)!).forEach(({ to, branch }, index) => {
      const lane = index ? last + 1 : column,
        known = places.get(to);
      const through = [];
      for (let r = row + 1; r < rowOf.get(to)!; r++)
        through.push({ column: lane, row: r });
      if (through.length) last = Math.max(last, lane);
      if (!known) last = Math.max(last, place(to, lane));
      edges.push({ from: id, to, branch, through });
    });
    return last;
  };
  for (const root of roots)
    if (!places.has(root)) columns = place(root, columns) + 1;
  return {
    places,
    edges,
    columns,
    rows: Math.max(0, ...[...places.values()].map((p) => p.row + 1)),
  };
}
