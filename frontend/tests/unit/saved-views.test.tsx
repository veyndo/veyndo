/** Saved views: the chosen columns and steps of a list, every lost part with its reason, one editor for drafts and changes, and a list that works without an AI. */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { studioRegistry } from "../../src/admin/shell/registry/first-party";
import SavedViewsRoute from "../../../components/studio/ui/admin/views/SavedViewsRoute";
import SidebarViews from "../../../components/studio/ui/admin/views/SidebarViews";
import DescribedViewCard from "../../../components/studio/ui/admin/views/DescribedViewCard";
import { useViewLists } from "../../../components/studio/ui/admin/views/view-lists";
import {
  moved,
  narrowed,
  NEW_VIEW,
  openDescribed,
  takeDescribed,
  viewTitle,
  without,
  type LostPart,
  type SourceOffer,
  type ViewDefinition,
} from "../../../components/studio/ui/admin/views/view-model";

const definition: ViewDefinition = {
  source: "rentals",
  filter: { due: "today", risk: ["overdue", "needed"], model: "crane-hire" },
  columns: ["risk", "machine", "due"],
  order: { by: "end", direction: "asc" },
  actions: ["return_clean", "claim_damage"],
};
const summary = {
  id: "returns",
  titles: { "en-GB": "Due today", "de-DE": "Heute fällig" },
  source: "rentals",
  sharedRole: null,
  own: true,
  forMe: true,
  mayChange: true,
  mayRemove: true,
  revision: 3,
};
const overview = (more: object = {}) => ({
  elements: [
    summary,
    {
      ...summary,
      id: "others",
      titles: { "de-DE": "Andere" },
      forMe: false,
      sharedRole: "desk",
    },
  ],
  mayShare: true,
  mainLocale: "de-DE",
  locales: ["de-DE", "en-GB"],
  lost: [],
  ...more,
});
const lost = (more: Partial<LostPart>): LostPart => ({
  part: "column",
  name: "deposit",
  reason: "unknown",
  kept: false,
  ...more,
});
const row = {
  id: "r-1",
  orderId: "o-1",
  resourceKey: "crane-1",
  risk: "needed",
  neededAt: 1_797_086_400,
  dueAt: 1_797_000_000,
  actions: [
    {
      id: "return_clean",
      operation: "commerce.rentals.transition",
      arguments: { id: "r-1", action: "return_clean" },
      fields: [],
    },
  ],
};
const answer = (more: object = {}) => ({
  source: "rentals",
  columns: definition.columns.map((id) => ({ id, label: null })),
  works: definition,
  lost: [],
  elements: [row],
  nextCursor: null,
  total: 1,
  orderNumbers: { "o-1": "10021" },
  withheld: [],
  view: { ...summary, definition },
  ...more,
});
const rentals: SourceOffer = {
  name: "rentals",
  filters: [
    { name: "model", entry: "word", choices: [{ value: "active" }] },
    {
      name: "risk",
      entry: "words",
      choices: [
        { value: "overdue" },
        { value: "needed" },
        { value: "not_collected" },
      ],
    },
    {
      name: "due",
      entry: "word",
      choices: [{ value: "today" }, { value: "week" }],
    },
  ],
  columns: ["machine", "order", "state", "from", "due", "risk", "deposit"].map(
    (id) => ({ id }),
  ),
  orders: ["created", "end"],
  actions: [{ id: "return_clean" }, { id: "claim_damage" }],
  resting: false,
};
const sources = {
  sources: [
    rentals,
    { ...rentals, name: "products", filters: [], actions: [], orders: [] },
  ],
  roles: [
    { id: "desk", name: { "en-GB": "Front desk", "de-DE": "Empfang" } },
    { id: "viewer", name: null },
  ],
  lost: [],
};

function show(
  view: string | undefined,
  answers: Record<string, unknown> = {},
  studio: object = {},
) {
  const request = vi.fn(
    async (
      path: string,
      _body?: unknown,
      method?: string,
    ): Promise<unknown> => {
      const [route] = path.split("?");
      const key = method && method !== "GET" ? `${method} ${route}` : route;
      const known: Record<string, unknown> = {
        "/api/studio/views": overview(),
        "/api/studio/views/returns": answer(),
        "/api/studio/views/sources": sources,
        "/api/studio/views/preview": answer({ view: undefined }),
        "PUT /api/studio/views/returns": { id: "returns", revision: 4 },
        "DELETE /api/studio/views/returns": { id: "returns", removed: true },
        ...answers,
      };
      const value = known[key] ?? known[route];
      if (value instanceof Error) throw value;
      return value;
    },
  );
  const context = {
    request,
    access: ["orders.read"],
    connected: true,
    tab: "savedViews",
    view,
    selectTab: vi.fn(),
    openEntity: vi.fn(),
    intent: vi.fn(),
    ...studio,
  };
  render(
    <LocaleProvider>
      <QueryProvider scope={`views:${Math.random()}`}>
        <StudioContext.Provider value={context as never}>
          <SidebarViews onGo={() => {}} />
          <SavedViewsRoute />
        </StudioContext.Provider>
      </QueryProvider>
    </LocaleProvider>,
  );
  return context;
}
const columns = async () =>
  (await screen.findAllByRole("columnheader")).map((one) => one.textContent);
const asked = (context: ReturnType<typeof show>, method: string) =>
  context.request.mock.calls.find((call) => call[2] === method);

afterEach(() => {
  takeDescribed();
});

describe("saved views", () => {
  it("shows the chosen columns in their order, the reason and the steps of the entry", async () => {
    const context = show("returns");
    expect(
      await screen.findByRole("heading", { name: "Due today" }),
    ).toBeInTheDocument();
    expect(await columns()).toEqual([
      "At risk because",
      "Machine",
      "Due back",
      "Next steps",
    ]);
    expect(screen.getByText(/^Next booking: /)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Columns" })).toBeNull();
    expect(screen.queryByText(/^zone/)).toBeNull();
    expect(
      context.request.mock.calls.some(([path]) =>
        /^\/api\/studio\/views\/returns\?limit=30&zone=/.test(path),
      ),
    ).toBe(true);
    fireEvent.click(
      screen.getByRole("button", { name: /^Take back undamaged/ }),
    );
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });

  it("names every lost part with its reason and keeps what works", async () => {
    show("returns", {
      "/api/studio/views/returns": answer({
        columns: [{ id: "machine", label: null }],
        works: { ...definition, columns: ["machine"], actions: [] },
        lost: [
          lost({
            part: "action",
            name: "return_clean",
            reason: "right",
            about: "orders.write",
          }),
          lost({ name: "app:care:plan:visit", reason: "app", about: "care" }),
          lost({
            part: "filter",
            name: "model",
            reason: "model",
            about: "crane-hire",
            kept: true,
          }),
          lost({ part: "filter", name: "state", about: "waiting" }),
          lost({ name: "deposit" }),
        ],
      }),
    });
    expect(await columns()).toEqual(["Machine"]);
    const notice = screen
      .getByText("Parts of this view are missing")
      .closest("div")!;
    const reasons = within(notice)
      .getAllByRole("listitem")
      .map((one) => one.textContent?.trim());
    expect(reasons).toEqual([
      "Step Take back undamaged: left out, because your role does not have the right “Manage orders and fulfillment”.",
      "Column visit (care): left out, because the app care is removed or switched off, or its version no longer has this field.",
      "Filter Business model: “crane-hire” is no longer an active business model. Its entries are still shown.",
      "Filter Status: “waiting” is not applied, because this shop does not have it any more. Without this filter the list shows more entries than before.",
      "Column Deposit: left out, because this shop does not have it any more.",
    ]);
  });

  it("shows no entries of a list the member may not read", async () => {
    show("returns", {
      "/api/studio/views/returns": answer({
        columns: [],
        elements: [],
        lost: [
          lost({
            part: "source",
            name: "rentals",
            reason: "right",
            about: "orders.read",
          }),
        ],
      }),
    });
    expect(
      await screen.findByText(/^List .*does not have the right “View orders”/),
    ).toBeInTheDocument();
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("puts the member's views into the navigation and every view into the list", async () => {
    const context = show(undefined);
    const group = await screen.findByRole("group", { name: "My views" });
    expect(
      await within(group).findByRole("button", { name: "Due today" }),
    ).toBeInTheDocument();
    expect(within(group).queryByRole("button", { name: "Andere" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Andere" }));
    expect(context.selectTab).toHaveBeenCalledWith("savedViews", "others");
    fireEvent.change(screen.getByLabelText("Describe what you want to see"), {
      target: { value: "Rentals due today" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Ask the assistant for a draft" }),
    );
    expect(context.intent).toHaveBeenCalledWith("Rentals due today");
  });

  it("works without an AI and says what is missing", async () => {
    const context = show(undefined, {
      "/api/studio/views": overview({
        lost: [lost({ part: "sentence", name: "sentence", reason: "ai" })],
      }),
    });
    expect(await screen.findByText(/^No AI is connected/)).toBeInTheDocument();
    expect(screen.queryByLabelText("Describe what you want to see")).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: "Build a view by hand" }),
    );
    expect(context.selectTab).toHaveBeenCalledWith("savedViews", NEW_VIEW);
  });

  it("opens a described view as a draft and saves what the member left of it", async () => {
    openDescribed({ title: "Heute gefährdet", definition });
    const context = show(NEW_VIEW);
    expect(await screen.findByText(/^This is a draft/)).toBeInTheDocument();
    expect(await screen.findByLabelText("Name")).toHaveValue("Heute gefährdet");
    fireEvent.click(await screen.findByLabelText("Not collected"));
    fireEvent.click(
      screen.getByRole("button", { name: "Move “Machine” to the left" }),
    );
    fireEvent.click(screen.getByLabelText("Report damage"));
    expect(
      within(screen.getByLabelText("Who sees it"))
        .getAllByRole("option")
        .map((one) => one.textContent),
    ).toEqual([
      "Only for you",
      "Shared with: Front desk",
      "Shared with: Viewer",
    ]);
    fireEvent.change(screen.getByLabelText("Who sees it"), {
      target: { value: "desk" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save view" }));
    await waitFor(() => expect(asked(context, "PUT")).toBeDefined());
    const [path, body] = asked(context, "PUT")!;
    expect(path).toMatch(/^\/api\/studio\/views\/view_[0-9a-f]{20}$/);
    expect(body).toEqual({
      revision: 0,
      titles: { "en-GB": "Heute gefährdet" },
      sharedRole: "desk",
      definition: {
        ...definition,
        filter: {
          ...definition.filter,
          risk: ["overdue", "needed", "not_collected"],
        },
        columns: ["machine", "risk", "due"],
        actions: ["return_clean"],
      },
    });
    await waitFor(() => expect(context.selectTab).toHaveBeenCalled());
  });

  it("changes a saved view in the same editor and takes a lost part out", async () => {
    const gone = { ...definition, columns: ["machine", "margin"] };
    const page = {
      columns: [{ id: "machine", label: null }],
      lost: [lost({ name: "margin" })],
    };
    const context = show("returns", {
      "/api/studio/views/returns": answer({
        ...page,
        view: { ...summary, definition: gone },
      }),
      "/api/studio/views/preview": answer({ ...page, view: undefined }),
      "PUT /api/studio/views/returns": { id: "returns", revision: 4 },
    });
    fireEvent.click(await screen.findByRole("button", { name: "Change view" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "Take out margin" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Save view" }));
    await waitFor(() => expect(asked(context, "PUT")).toBeDefined());
    expect(asked(context, "PUT")![1]).toMatchObject({
      revision: 3,
      titles: summary.titles,
      definition: { columns: ["machine"] },
    });
  });

  it("keeps the draft and says why when saving is refused", async () => {
    show("returns", {
      "PUT /api/studio/views/returns": new Error("The view changed meanwhile"),
    });
    fireEvent.click(await screen.findByRole("button", { name: "Change view" }));
    fireEvent.click(await screen.findByRole("button", { name: "Save view" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The view was not savedThe view changed meanwhile",
    );
    expect(screen.getByLabelText("What it lists")).toHaveValue("rentals");
  });

  it("asks before it deletes a view and says for whom", async () => {
    const context = show("returns", {
      "/api/studio/views/returns": answer({
        view: { ...summary, sharedRole: "desk", definition },
      }),
      "DELETE /api/studio/views/returns": { id: "returns", removed: true },
    });
    fireEvent.click(await screen.findByRole("button", { name: "Change view" }));
    fireEvent.click(await screen.findByRole("button", { name: "Delete view" }));
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent("everybody it is shared with");
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Delete view" }),
    );
    await waitFor(() =>
      expect(asked(context, "DELETE")?.[0]).toBe(
        "/api/studio/views/returns?revision=3",
      ),
    );
  });

  it("says in the conversation what a described view holds, and saves nothing", async () => {
    const open = vi.fn();
    const request = vi.fn(async () => sources);
    const described = { title: "Due today", definition };
    render(
      <LocaleProvider>
        <QueryProvider scope="described">
          <DescribedViewCard
            described={described}
            request={request as never}
            busy={false}
            onOpen={open}
          />
        </QueryProvider>
      </LocaleProvider>,
    );
    const card = await screen.findByRole("region", {
      name: "Draft of a view: Due today",
    });
    expect(card).toHaveTextContent(
      "At risk: Overdue, Needed for the next booking",
    );
    expect(card).toHaveTextContent(
      "Columns: At risk because, Machine, Due back",
    );
    fireEvent.click(
      within(card).getByRole("button", { name: "Check and save the view" }),
    );
    expect(open).toHaveBeenCalledWith(described);
    expect(request).toHaveBeenCalledTimes(1);
  });

  it("has a plain name for every filter, column, order and step the server offers", () => {
    const read = (path: string) =>
      readFileSync(resolve(__dirname, "../../..", path), "utf8");
    const server =
      read("components/studio/src/domain/view_sources.rs").split(
        "mod tests",
      )[0] + read("src/modular_commerce/view_sources.rs");
    const words = (pattern: RegExp) => [
      ...new Set([...server.matchAll(pattern)].map((match) => match[1])),
    ];
    const names = new Set(
      ["orders", "customers", "products"].concat(
        "rentals entitlements reservations pools usage splits agreements".split(
          " ",
        ),
      ),
    );
    const known = new Set<string>();
    for (const source of names) {
      const { result, unmount } = renderHook(
        () => useViewLists({ source, mainLocale: "en-GB" }),
        {
          wrapper: ({ children }) => (
            <LocaleProvider>
              <QueryProvider scope={source}>{children}</QueryProvider>
            </LocaleProvider>
          ),
        },
      );
      act(() => {});
      expect(result.current.listName(source)).not.toBe(source);
      result.current.list?.columns.forEach((column) => known.add(column.id));
      for (const filter of words(/FilterField::new\(\s*"(\w+)"/g))
        if (filter !== "appFilter")
          expect(result.current.filterName(filter), filter).not.toBe(filter);
      for (const step of words(
        /\("(free|resize|reserve|read|rate|release|refund|settle)"/g,
      ))
        expect(result.current.stepName(step), step).not.toBe(step);
      unmount();
    }
    const columnsOfServer = words(/\bcolumn\(\s*"(\w+)"/g);
    expect(columnsOfServer.length).toBeGreaterThan(20);
    expect(columnsOfServer.filter((column) => !known.has(column))).toEqual([]);
  });

  it("accepts the address of a member's own view and refuses other shapes", () => {
    expect(studioRegistry.view("savedViews", "due_today")).toBe("due_today");
    expect(studioRegistry.view("savedViews", NEW_VIEW)).toBe(NEW_VIEW);
    expect(studioRegistry.view("savedViews", "<b>")).toBeUndefined();
    expect(studioRegistry.view("mandates", "m:Lena.2")).toBe("m:Lena.2");
    expect(studioRegistry.view("orders", "due_today")).toBeUndefined();
    expect(studioRegistry.canOpen("savedViews", ["pos.use"], "x")).toBe(false);
  });

  it("changes a definition without touching its other parts", () => {
    expect(moved(["a", "b", "c"], "c", -1)).toEqual(["a", "c", "b"]);
    expect(moved(["a", "b"], "a", -1)).toEqual(["a", "b"]);
    expect(narrowed(definition, "due", "").filter).not.toHaveProperty("due");
    expect(
      without(
        definition,
        lost({ part: "filter", name: "risk", about: "needed" }),
      ).filter,
    ).toEqual({ ...definition.filter, risk: ["overdue"] });
    expect(
      without(definition, lost({ part: "filter", name: "model", about: "x" }))
        .filter,
    ).not.toHaveProperty("model");
    expect(viewTitle({ "es-ES": "Hoy" }, "fr-FR", "de-DE")).toBe("Hoy");
  });
});
