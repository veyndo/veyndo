/** The drawing of a flow follows its branches: steps run downwards, "no" stands beside "yes" and no line crosses a step. */
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import FlowTopology from "../../../components/marketing/ui/admin/automation/FlowTopology";
import {
  flowLayout,
  type FlowLayout,
} from "../../../components/marketing/ui/admin/automation/flow-layout";
import type {
  FlowNode,
  Pipeline,
} from "../../../components/marketing/ui/admin/automation/pipeline-types";
import { LocaleScope } from "../../src/shared/i18n/i18n";

const note = (id: string, next: string | null = null): FlowNode => ({
  id,
  kind: "action",
  action: "note",
  config: {},
  next,
});
const ask = (
  id: string,
  on_true: string | null,
  on_false: string | null,
): FlowNode => ({
  id,
  kind: "condition",
  condition: { type: "alwaysValid" },
  on_true,
  on_false,
});
const cells = (layout: FlowLayout) =>
  [...layout.places].map(([id, p]) => `${id}@${p.column},${p.row}`).sort();
/** Every cell a line passes must be free. */
function crossings(layout: FlowLayout) {
  const taken = new Map(
    [...layout.places].map(([id, p]) => [`${p.column},${p.row}`, id]),
  );
  return layout.edges.flatMap((e) =>
    e.through
      .map((p) => taken.get(`${p.column},${p.row}`))
      .filter(Boolean)
      .map((id) => `${e.from}>${e.to} crosses ${id}`),
  );
}

it("runs down each branch and sets the other one beside it", () => {
  const layout = flowLayout({
    entry: "tag",
    nodes: [
      note("tag", "partner"),
      ask("partner", "call", "card"),
      note("call"),
      note("card", "wait"),
      { id: "wait", kind: "delay", seconds: 60, next: "fit" },
      note("fit"),
    ],
  });
  expect(cells(layout)).toEqual([
    "call@0,2",
    "card@1,2",
    "fit@1,4",
    "partner@0,1",
    "tag@0,0",
    "wait@1,3",
  ]);
  expect([layout.columns, layout.rows]).toEqual([2, 5]);
});

it("leads a branch around the steps of the other one until both meet", () => {
  const layout = flowLayout({
    entry: "if",
    nodes: [
      ask("if", "a", "end"),
      note("a", "b"),
      note("b", "end"),
      note("end"),
    ],
  });
  expect(cells(layout)).toEqual(["a@0,1", "b@0,2", "end@0,3", "if@0,0"]);
  expect(layout.edges.find((e) => e.branch === "no")?.through).toEqual([
    { column: 1, row: 1 },
    { column: 1, row: 2 },
  ]);
  expect(crossings(layout)).toEqual([]);
});

it("keeps every step in a cell of its own and every line off the steps", () => {
  // A fixed sequence instead of chance, so a failure repeats.
  let seed = 7;
  const pick = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (let run = 0; run < 300; run++) {
    const size = 1 + pick(14);
    const later = (i: number) =>
      i + 1 < size && pick(5) ? `n${i + 1 + pick(size - i - 1)}` : null;
    const flow: Pipeline = {
      entry: "n0",
      nodes: Array.from({ length: size }, (_, i) =>
        pick(2) ? ask(`n${i}`, later(i), later(i)) : note(`n${i}`, later(i)),
      ),
    };
    const layout = flowLayout(flow);
    const places = [...layout.places.values()].map(
      (p) => `${p.column},${p.row}`,
    );
    expect(places).toHaveLength(size);
    expect(new Set(places).size, JSON.stringify(flow)).toBe(size);
    expect(crossings(layout), JSON.stringify(flow)).toEqual([]);
    for (const edge of layout.edges)
      expect(layout.places.get(edge.to)!.row).toBeGreaterThan(
        layout.places.get(edge.from)!.row,
      );
  }
});

it("draws a flow that leads back to an earlier step or names one that is gone", () => {
  const layout = flowLayout({
    entry: "gone",
    nodes: [note("a", "b"), note("b", "a"), note("c", "missing")],
  });
  expect(layout.places.size).toBe(3);
  expect(flowLayout({ entry: "", nodes: [] })).toMatchObject({
    columns: 0,
    rows: 0,
  });
});

it("opens a step from the drawing", async () => {
  const select = vi.fn();
  render(
    <LocaleScope locale="en-GB">
      <FlowTopology
        value={{
          entry: "if",
          nodes: [ask("if", "a", "b"), note("a"), note("b")],
        }}
        labels={{ b: "Send a card" }}
        onSelect={select}
      />
    </LocaleScope>,
  );
  await userEvent
    .setup()
    .click(screen.getByRole("button", { name: "3 Send a card" }));
  expect(select).toHaveBeenCalledWith("b");
  expect(screen.getByText("Yes")).toBeTruthy();
  expect(screen.getByText("No")).toBeTruthy();
});
