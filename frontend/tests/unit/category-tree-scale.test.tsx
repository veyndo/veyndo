/** Category tree acceptance at 50,000 nodes: computing rows, rendering, scrolling, expanding, collapsing and a drag and drop move each finish under 200 ms; drops into the own subtree are refused and a move sends one revisioned PUT. */
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import CategoriesWorkspace from "../../../components/catalog/ui/admin/catalog/CategoriesWorkspace";
import CategoryTreeList, {
  ROW,
  windowOf,
} from "../../../components/catalog/ui/admin/catalog/CategoryTreeList";
import {
  dropPlacement,
  placeAt,
  visibleRows,
  type Level,
  type TreeNode,
} from "../../../components/catalog/ui/admin/catalog/useCategoryTree";

const BUDGET_MS = 200;
const node = (
  id: string,
  parentId: string | null,
  path: string[],
  childCount: number,
  position = 0,
): TreeNode =>
  ({
    id,
    parentId,
    position,
    revision: 1,
    path,
    childCount,
    data: {
      active: true,
      visible: true,
      type: "page",
      translations: { en: { name: "Name " + id } },
    },
  }) as TreeNode;

/** 50 top categories with 1,000 children each: 50,050 loaded nodes. */
function scale() {
  const levels: Record<string, Level> = {
    "": { nodes: [], next: null, loading: false },
  };
  for (let t = 0; t < 50; t++) {
    const top = node(`t${t}`, null, [`t${t}`], 1000, t);
    levels[""].nodes.push(top);
    levels[top.id] = {
      nodes: Array.from({ length: 1000 }, (_, i) =>
        node(`t${t}-${i}`, top.id, [top.id, `t${t}-${i}`], 0, i),
      ),
      next: null,
      loading: false,
    };
  }
  return levels;
}
function timed<T>(
  label: string,
  work: () => T,
  timings: Record<string, number>,
) {
  const start = performance.now();
  const value = work();
  timings[label] = performance.now() - start;
  return value;
}

it("keeps every tree action under 200 ms with 50,000 loaded categories", () => {
  const timings: Record<string, number> = {};
  const levels = scale();
  const all = new Set(levels[""].nodes.map((n) => n.id));
  const rows = timed(
    "rows (all expanded)",
    () => visibleRows(levels, all),
    timings,
  );
  expect(rows.filter((r) => r.kind === "node")).toHaveLength(50_050);
  const props = {
    selectedId: undefined,
    canWrite: true,
    name: (n: TreeNode) => "Name " + n.id,
    onToggle: vi.fn(),
    onOpen: vi.fn(),
    onMore: vi.fn(),
    onMove: vi.fn(),
  };
  const view = timed(
    "first render",
    () =>
      render(
        <LocaleProvider>
          <CategoryTreeList rows={rows} {...props} />
        </LocaleProvider>,
      ),
    timings,
  );
  // Only the window is in the document, not 50,000 rows.
  expect(
    view.container.querySelectorAll("[role=treeitem]").length,
  ).toBeLessThan(80);
  const tree = screen.getByRole("tree");
  timed(
    "scroll to row 30,000",
    () =>
      act(() => {
        tree.scrollTop = 30_000 * ROW;
        fireEvent.scroll(tree);
      }),
    timings,
  );
  expect(screen.getByText(/Name t29-979$/)).toBeTruthy();
  const collapsed = new Set(all);
  collapsed.delete("t29");
  timed(
    "collapse one top category",
    () => {
      const next = visibleRows(levels, collapsed);
      view.rerender(
        <LocaleProvider>
          <CategoryTreeList rows={next} {...props} />
        </LocaleProvider>,
      );
    },
    timings,
  );
  timed(
    "expand it again",
    () => {
      const next = visibleRows(levels, all);
      view.rerender(
        <LocaleProvider>
          <CategoryTreeList rows={next} {...props} />
        </LocaleProvider>,
      );
    },
    timings,
  );
  const items = view.container.querySelectorAll<HTMLElement>("[role=treeitem]");
  const from = items[0],
    to = items[5];
  timed(
    "drag and drop",
    () => {
      fireEvent.dragStart(from, {
        dataTransfer: { setData() {}, effectAllowed: "" },
      });
      fireEvent.dragOver(to, {
        clientY: ROW / 2,
        dataTransfer: { dropEffect: "" },
      });
      fireEvent.drop(to, { clientY: ROW / 2, dataTransfer: {} });
    },
    timings,
  );
  expect(props.onMove).toHaveBeenCalledTimes(1);
  expect(props.onMove.mock.calls[0][0].id).toBe(from.dataset.category);
  expect(props.onMove.mock.calls[0][1].id).toBe(to.dataset.category);
  expect(props.onMove.mock.calls[0][2]).toBe("inside");
  console.info(
    "category tree, 50,050 nodes:",
    Object.entries(timings)
      .map(([k, v]) => `${k} ${v.toFixed(1)} ms`)
      .join(" · "),
  );
  for (const [action, ms] of Object.entries(timings))
    expect(ms, action).toBeLessThan(BUDGET_MS);
});

it("refuses drops into the own subtree and places drops next to or inside a target", () => {
  const parent = node("a", null, ["a"], 1, 3),
    child = node("b", "a", ["a", "b"], 0, 0),
    other = node("c", null, ["c"], 0, 7);
  expect(dropPlacement(parent, child, "inside")).toBeNull();
  expect(dropPlacement(parent, parent, "after")).toBeNull();
  expect(dropPlacement(child, other, "inside")).toEqual({
    parentId: "c",
    position: 0,
  });
  expect(dropPlacement(child, other, "before")).toEqual({
    parentId: null,
    position: 7,
  });
  expect(dropPlacement(child, other, "after")).toEqual({
    parentId: null,
    position: 8,
  });
  expect([placeAt(2, 44), placeAt(22, 44), placeAt(40, 44)]).toEqual([
    "before",
    "inside",
    "after",
  ]);
  expect(windowOf(0, 0, 10)).toEqual({ first: 0, last: 10 });
  expect(windowOf(44_000, 560, 50_000).first).toBe(988);
});

it("moves a dropped category with one revisioned PUT and reloads both levels", async () => {
  const top = [
    node("chairs", null, ["chairs"], 0, 0),
    node("tables", null, ["tables"], 1, 1),
  ];
  const request = vi.fn(
    async (path: string, _body?: unknown, method?: string) => {
      if (method === "PUT") return { id: "chairs", revision: 2 };
      const query = new URLSearchParams(path.split("?")[1] ?? "");
      if (query.get("parentId") === "")
        return { elements: top, nextCursor: null };
      if (query.get("parentId") === "tables")
        return {
          elements: [node("chairs", "tables", ["tables", "chairs"], 0)],
          nextCursor: null,
        };
      return { elements: [] };
    },
  );
  render(
    <LocaleProvider>
      <CategoriesWorkspace request={request} onRefresh={() => {}} />
    </LocaleProvider>,
  );
  await screen.findByRole("button", { name: /Name tables/ });
  const [from, to] = document.querySelectorAll<HTMLElement>("[role=treeitem]");
  fireEvent.dragStart(from, {
    dataTransfer: { setData() {}, effectAllowed: "" },
  });
  fireEvent.dragOver(to, {
    clientY: ROW / 2,
    dataTransfer: { dropEffect: "" },
  });
  fireEvent.drop(to, { clientY: ROW / 2, dataTransfer: {} });
  await screen.findByText("Category moved.");
  const put = request.mock.calls.find(([, , m]) => m === "PUT")!;
  expect(put[0]).toBe("/api/merchant/categories/chairs");
  expect(put[1]).toMatchObject({
    revision: 1,
    parentId: "tables",
    position: 0,
  });
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/categories?parentId=tables&limit=100",
    ),
  );
  expect(
    screen.getByRole("button", { name: "Hide subcategories" }),
  ).toBeTruthy();
});

it("gives a new category its place in the catalogue however early it is created", async () => {
  let answer: (level: unknown) => void = () => {};
  const level = new Promise<unknown>((resolve) => {
    answer = resolve;
  });
  const request = vi.fn(async (_path: string, body?: any, method?: string) =>
    method === "POST" ? { ...body, id: "new", revision: 1 } : level,
  );
  render(
    <LocaleProvider>
      <CategoriesWorkspace request={request} onRefresh={() => {}} />
    </LocaleProvider>,
  );
  const create = screen.getByRole("button", {
    name: /Create category|New category/,
  });
  expect(create).toBeDisabled();
  answer({
    elements: [node("catalog-root", null, ["catalog-root"], 0)],
    nextCursor: null,
  });
  await waitFor(() => expect(create).toBeEnabled());
  fireEvent.click(create);
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), {
    target: { value: "Summer Edit" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save category" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/categories",
      expect.objectContaining({ parentId: "catalog-root" }),
      "POST",
    ),
  );
});
