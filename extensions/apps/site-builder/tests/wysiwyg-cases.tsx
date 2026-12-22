/** WYSIWYG canvas editing through typed commands: toolbar per breakpoint, spacing handle, inline text, layers with multi-select, clipboard, command palette, header/footer chrome, agent tracked changes, autosave and revision conflicts. */
import {
  act,
  render,
  screen,
  fireEvent,
  waitFor,
  within,
  expect,
  it,
  vi,
} from "../../../../frontend/tests/unit/package-test-support";
import { LocaleScope } from "../../../../frontend/src/shared/i18n/i18n";
import ShopDesigner from "../studio/ShopDesigner";
import { newBlock, newPage, pageFields, type Page } from "../model";
import { applyCommands, type Command } from "../commands";

localStorage.setItem("veyndo.designer.coach.v1", "done");

function shop(): Page {
  const page = {
    ...newPage("default", "en-GB", "Home"),
    slug: "home",
    revision: 4,
  };
  page.content.blocks = [
    { ...newBlock("hero", "en-GB", "Spring collection"), id: "hero" },
    { ...newBlock("text", "en-GB", "Our story"), id: "story" },
    { ...newBlock("products", "en-GB", "Bestsellers"), id: "grid" },
  ];
  return page;
}
const context = {
  mainLocale: "en-GB",
  locales: ["en-GB", "de-DE"],
  installed: ["site_builder", "site_forms"],
  channels: [{ id: "default", data: { name: { "en-GB": "Main" } } }],
  catalogue: {
    elements: [
      { id: "bag", name: "Canvas bag", price: 40, currency: "EUR", media: [] },
    ],
  },
};
type Saved = { id: string; revision: number; fields: Record<string, unknown> };
function server(
  options: {
    conflictOnce?: boolean;
    edit?: unknown;
    /** The server's merge of an unsaved draft into the page saved elsewhere. */
    merge?: (body: any, stored: Page) => unknown;
    /** A design proposal changes the page this way; its approval is answered when `applying` resolves. */
    propose?: (page: Page) => Page;
    applying?: Promise<void>;
  } = {},
) {
  let stored = shop();
  const saves: Saved[] = [];
  let conflict = options.conflictOnce;
  const request = vi.fn(async (path: string, body?: unknown): Promise<any> => {
    if (path.includes("/api/merchant/site/context")) return context;
    if (path.endsWith("editor_pages"))
      return { elements: [structuredClone(stored)], nextCursor: null };
    if (path.endsWith("save_page")) {
      const v = body as unknown as Saved;
      if (conflict || v.revision !== stored.revision) {
        conflict = false;
        // Someone else saved meanwhile: the server keeps its newer revision.
        stored = {
          ...stored,
          revision: stored.revision + 1,
          title: { "en-GB": "Home (edited elsewhere)" },
        };
        throw Object.assign(new Error("Revision changed"), { status: 409 });
      }
      saves.push(v);
      stored = {
        ...(v.fields as unknown as Page),
        id: v.id,
        revision: v.revision + 1,
      };
      return { id: v.id, revision: stored.revision, fields: v.fields };
    }
    if (path === "/api/merchant/site/plan")
      return {
        interpretation: "Calmer",
        sources: [],
        variants: [
          {
            taskId: "review",
            fields: pageFields(options.propose!(structuredClone(stored))),
            summary: "Calmer story",
          },
        ],
      };
    if (path === "/api/merchant/site/apply") {
      const next = options.propose!(structuredClone(stored));
      stored = { ...next, revision: stored.revision + 1 };
      await options.applying;
      return { applied: true, merged: [] };
    }
    if (path === "/api/merchant/site/merge")
      return options.merge?.(body, structuredClone(stored));
    if (path === "/api/merchant/site/edit") return options.edit;
    return { elements: [] };
  });
  return { request, saves, stored: () => stored };
}
async function openHome(request: ReturnType<typeof server>["request"]) {
  render(
    <LocaleScope locale="en-GB">
      <ShopDesigner
        request={request}
        workspace="wysiwyg"
        rights={[
          "channels.manage",
          "channels.read",
          "assistant.use",
          "environments.read",
        ]}
        sandbox
        onEnvironments={() => {}}
      />
    </LocaleScope>,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Open editor: Home" }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Properties" }));
}
const section = (id: string) =>
  document.querySelector<HTMLElement>(`section[data-block-id="${id}"]`)!;

it("edits appearance per breakpoint from the on-canvas toolbar, shows overrides and undoes through inverses", async () => {
  const { request } = server();
  await openHome(request);
  fireEvent.click(section("hero"));
  const toolbar = await screen.findByRole("toolbar", {
    name: "Section toolbar",
  });
  fireEvent.click(within(toolbar).getByRole("button", { name: "Center" }));
  expect(section("hero")).toHaveAttribute("data-align");
  expect(section("hero").style.getPropertyValue("--al-b")).toBe("center");
  fireEvent.change(
    within(toolbar).getByRole("combobox", { name: "Background" }),
    {
      target: { value: "accent" },
    },
  );
  expect(section("hero").style.getPropertyValue("--bg-b")).toBe(
    "var(--site-accent)",
  );
  // Mobile: a hidden override applies only there and is marked.
  fireEvent.click(screen.getByRole("button", { name: "Mobile" }));
  const mobile = screen.getByRole("toolbar", { name: "Section toolbar" });
  fireEvent.click(
    within(mobile).getByRole("button", { name: "Hide on mobile" }),
  );
  expect(section("hero").closest("[data-editor-block]")).toHaveAttribute(
    "data-hidden-m",
    "true",
  );
  expect(section("hero").closest("[data-editor-block]")).not.toHaveAttribute(
    "data-hidden-b",
  );
  expect(screen.getAllByText("mobile override").length).toBeGreaterThan(0);
  fireEvent.click(
    screen.getByRole("button", { name: "Reset mobile to all viewports" }),
  );
  expect(section("hero").closest("[data-editor-block]")).not.toHaveAttribute(
    "data-hidden-m",
  );
  // Three appearance commands, each undone by its inverse.
  const undo = document.querySelector<HTMLButtonElement>(
    '.designer-preview-bar [aria-label="Undo"]',
  )!;
  fireEvent.click(undo);
  expect(section("hero").closest("[data-editor-block]")).toHaveAttribute(
    "data-hidden-m",
    "true",
  );
  fireEvent.click(undo);
  fireEvent.click(undo);
  fireEvent.click(undo);
  expect(section("hero")).not.toHaveAttribute("data-align");
  expect(section("hero")).not.toHaveAttribute("data-tone");
});

it("changes spacing with the keyboard-operable handle and edits text in place", async () => {
  const { request } = server();
  await openHome(request);
  fireEvent.click(section("story"));
  const handle = await screen.findByRole("slider", { name: "Section spacing" });
  expect(handle).toHaveAttribute("aria-valuenow", "40");
  fireEvent.keyDown(handle, { key: "ArrowUp" });
  fireEvent.keyDown(handle, { key: "ArrowUp", shiftKey: true });
  expect(
    screen.getByRole("slider", { name: "Section spacing" }),
  ).toHaveAttribute("aria-valuenow", "60");
  expect(section("story").style.getPropertyValue("--pad-b")).toBe("60px");
  const heading = within(section("story")).getByRole("heading", {
    name: "Our story",
  });
  expect(heading).toHaveAttribute("contenteditable", "true");
  heading.textContent = "Made by hand";
  fireEvent.blur(heading);
  expect(
    within(section("story")).getByRole("heading", { name: "Made by hand" }),
  ).toBeInTheDocument();
});

it("selects several sections in the layers panel, duplicates, copies, pastes, moves and deletes them with shortcuts", async () => {
  const { request } = server();
  await openHome(request);
  fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
  const layers = screen.getByRole("listbox", { name: "Layers" });
  const rows = within(layers).getAllByRole("option");
  expect(rows.map((r) => r.textContent)).toEqual([
    "Announcement",
    "Navigation",
    "Spring collection",
    "Our story",
    "Bestsellers",
    "Footer note",
  ]);
  fireEvent.click(within(layers).getByRole("option", { name: /Our story/ }));
  fireEvent.click(within(layers).getByRole("option", { name: /Bestsellers/ }), {
    shiftKey: true,
  });
  expect(screen.getByText("2 sections selected")).toBeInTheDocument();
  fireEvent.keyDown(window, { key: "d", metaKey: true });
  expect(document.querySelectorAll("section[data-block-id]")).toHaveLength(5);
  fireEvent.keyDown(window, { key: "c", metaKey: true });
  expect(screen.getByText("2 sections copied")).toBeInTheDocument();
  fireEvent.keyDown(window, { key: "v", metaKey: true });
  expect(document.querySelectorAll("section[data-block-id]")).toHaveLength(7);
  fireEvent.keyDown(window, { key: "Delete" });
  expect(document.querySelectorAll("section[data-block-id]")).toHaveLength(5);
  fireEvent.click(
    within(layers).getAllByRole("option", { name: /Bestsellers/ })[0],
  );
  const order = () =>
    [...document.querySelectorAll("section[data-block-id]")].map((s) =>
      s.getAttribute("data-block-id"),
    );
  const before = order();
  fireEvent.keyDown(
    within(layers).getAllByRole("option", { name: /Bestsellers/ })[0],
    { key: "ArrowUp", altKey: true },
  );
  const after = order();
  const from = before.indexOf("grid");
  expect(after.indexOf("grid")).toBe(from - 1);
  fireEvent.keyDown(window, { key: "z", metaKey: true });
  expect(order()).toEqual(before);
});

it("runs any action from the ⌘K command palette", async () => {
  const { request } = server();
  await openHome(request);
  fireEvent.click(section("grid"));
  fireEvent.keyDown(window, { key: "k", metaKey: true });
  const search = screen.getByRole("combobox", { name: "Command palette" });
  fireEvent.change(search, { target: { value: "testimonial" } });
  expect(
    screen.getByRole("option", { name: "Insert Testimonial" }),
  ).toHaveAttribute("aria-selected", "true");
  fireEvent.keyDown(search, { key: "Enter" });
  expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();
  const ids = [...document.querySelectorAll("section[data-block-id]")].map(
    (s) => s.getAttribute("data-block-id"),
  );
  expect(ids).toHaveLength(4);
  expect(ids.indexOf("grid")).toBe(2);
  expect(section(ids[3]!)).toHaveAttribute("data-tone");
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  fireEvent.change(screen.getByRole("combobox", { name: "Command palette" }), {
    target: { value: "no such action" },
  });
  expect(screen.getByText("No matching action")).toBeInTheDocument();
  fireEvent.keyDown(screen.getByRole("combobox", { name: "Command palette" }), {
    key: "Escape",
  });
  expect(
    screen.queryByRole("combobox", { name: "Command palette" }),
  ).toBeNull();
});

it("edits the shop header announcement, navigation and footer in one content language", async () => {
  const { request } = server();
  await openHome(request);
  fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
  fireEvent.click(screen.getByRole("option", { name: /Announcement/ }));
  fireEvent.click(screen.getByRole("tab", { name: "Edit" }));
  const field = screen.getAllByRole("textbox", { name: /Announcement/ })[0];
  fireEvent.change(field, { target: { value: "Free shipping this week" } });
  expect(document.querySelector(".site-announcement")).toHaveTextContent(
    "Free shipping this week",
  );
  fireEvent.click(screen.getByRole("button", { name: "Add navigation link" }));
  fireEvent.change(screen.getAllByRole("textbox", { name: /Link text/ })[0], {
    target: { value: "Sale" },
  });
  expect(
    within(document.querySelector<HTMLElement>(".site-navigation")!).getByText(
      "Sale",
    ),
  ).toHaveAttribute("href", "#collection/all");
});

it("shows agent commands as tracked changes, accepts some, rejects others through inverses, and refuses invalid ones", async () => {
  const edit = {
    summary: "Shorter headline and a testimonial",
    revision: 5,
    changes: [
      {
        id: "change_1",
        command: {
          op: "setText",
          target: "hero",
          language: "en-GB",
          value: "Spring",
        },
        reason: "Shorter is easier to scan",
      },
      {
        id: "change_2",
        command: {
          op: "insertSection",
          at: 1,
          // Model output carries only what it changes; the command fills the section shape.
          block: {
            id: "quote",
            kind: "text",
            text: { "en-GB": "Loved by customers" },
          },
        },
        reason: "Social proof after the hero",
      },
      {
        id: "change_3",
        command: { op: "setTheme", token: "accent", value: "#c2410c" },
        reason: "Brand colour on buttons",
        outsideSelection: false,
      },
    ],
    refused: [{ index: 3, code: "unknownTarget", field: "target" }],
    explanation: { actions: [{}, {}, {}] },
  };
  const { request, saves } = server({ edit });
  await openHome(request);
  fireEvent.click(section("hero"));
  fireEvent.click(screen.getByRole("button", { name: "Agent" }));
  const box = await screen.findByRole("textbox", { name: "Your instruction" });
  expect(
    screen.getAllByText("Editing: Spring collection").length,
  ).toBeGreaterThan(0);
  fireEvent.change(box, {
    target: { value: "Make this headline shorter and add a testimonial" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await screen.findByText(
    "1 proposed changes were refused because they failed validation.",
  );
  const sent = request.mock.calls.find(
    ([p]) => p === "/api/merchant/site/edit",
  )![1] as Record<string, unknown>;
  expect(sent).toMatchObject({
    selection: ["hero"],
    breakpoint: "base",
    language: "en-GB",
    instruction: "Make this headline shorter and add a testimonial",
  });
  // Live in the canvas, marked as tracked.
  expect(
    within(section("hero")).getByRole("heading", { name: "Spring" }),
  ).toBeInTheDocument();
  expect(section("quote")).toBeInTheDocument();
  expect(section("quote").closest("[data-editor-block]")).toHaveClass(
    "is-tracked",
  );
  const tracked = screen.getByRole("region", { name: /Tracked changes/ });
  expect(
    within(tracked).getByText("Shorter is easier to scan"),
  ).toBeInTheDocument();
  const items = within(tracked).getAllByRole("listitem");
  fireEvent.click(within(items[0]).getByRole("button", { name: "Accept" }));
  fireEvent.click(within(items[1]).getByRole("button", { name: "Reject" }));
  expect(document.querySelector('section[data-block-id="quote"]')).toBeNull();
  expect(
    within(section("hero")).getByRole("heading", { name: "Spring" }),
  ).toBeInTheDocument();
  fireEvent.click(within(tracked).getByRole("button", { name: "Reject all" }));
  expect(within(tracked).getAllByText("Rejected")).toHaveLength(2);
  // Autosave resumes once nothing is pending; the saved page has the accepted change only.
  await waitFor(() => expect(saves.length).toBeGreaterThan(0), {
    timeout: 4000,
  });
  const last = saves.at(-1)!.fields as unknown as Page;
  expect(last.content.blocks.map((b) => b.id)).toEqual([
    "hero",
    "story",
    "grid",
  ]);
  expect(last.content.blocks[0].text["en-GB"]).toBe("Spring");
  expect(last.theme.accent).toBeUndefined();
});

it("protects a section from AI changes, names what the agent had to leave alone, and lifts the protection again", async () => {
  const edit = {
    summary: "Shorter headline",
    revision: 5,
    changes: [
      {
        id: "change_1",
        command: {
          op: "setText",
          target: "story",
          language: "en-GB",
          value: "How we work",
        },
        reason: "Clearer",
      },
    ],
    refused: [{ index: 0, code: "protectedSection", field: "hero" }],
    explanation: { actions: [{}] },
  };
  const { request, saves } = server({ edit });
  await openHome(request);
  fireEvent.click(section("hero"));
  fireEvent.click(
    screen.getByRole("button", { name: "Protect from AI changes" }),
  );
  expect(
    screen.getByRole("button", { name: "Protected from AI changes" }),
  ).toHaveAttribute("aria-pressed", "true");
  // The mark is part of the saved page, so the server can hold every AI writer to it.
  await waitFor(() => expect(saves.length).toBeGreaterThan(0), {
    timeout: 4000,
  });
  const saved = saves.at(-1)!.fields as unknown as Page;
  expect(saved.content.blocks.map((b) => b.protected)).toEqual([
    true,
    undefined,
    undefined,
  ]);
  // With only the protected section selected the agent has nothing to do.
  fireEvent.click(screen.getByRole("button", { name: "Agent" }));
  const box = await screen.findByRole("textbox", { name: "Your instruction" });
  fireEvent.change(box, { target: { value: "Make it shorter" } });
  expect(screen.getByRole("button", { name: "Send" })).toBeDisabled();
  expect(
    screen.getAllByText(/“Spring collection” is protected from AI changes/)
      .length,
  ).toBeGreaterThan(0);
  // On the whole page it works around the section and says so.
  fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
  const layers = screen.getByRole("listbox", { name: "Layers" });
  expect(
    within(
      within(layers).getByRole("option", { name: /Spring collection/ }),
    ).getByLabelText("Protected from AI changes"),
  ).toBeInTheDocument();
  fireEvent.click(within(layers).getByRole("option", { name: /Our story/ }), {
    shiftKey: true,
  });
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  fireEvent.change(
    await screen.findByRole("textbox", { name: "Your instruction" }),
    { target: { value: "Make both shorter" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  expect(
    await screen.findByText("Protected and left unchanged: Spring collection"),
  ).toBeInTheDocument();
  expect(screen.queryByText(/failed validation/)).toBeNull();
  // The merchant edits the protected section and lifts the protection.
  fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
  fireEvent.click(
    within(screen.getByRole("listbox", { name: "Layers" })).getByRole(
      "option",
      { name: /Spring collection/ },
    ),
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Protected from AI changes" }),
  );
  expect(
    screen.getByRole("button", { name: "Protect from AI changes" }),
  ).toHaveAttribute("aria-pressed", "false");
});

const mergedDraft = (stored: Page, draft: Page, conflicts: unknown[] = []) => ({
  key: "draft",
  kind: "page",
  id: stored.id,
  started: 4,
  revision: stored.revision,
  document: {
    ...pageFields(stored),
    content: draft.content,
  },
  conflicts,
  protected: [],
  open: conflicts.length > 0,
});
const editElsewhere = async (request: ReturnType<typeof server>["request"]) => {
  await openHome(request);
  fireEvent.click(section("story"));
  fireEvent.click(
    within(screen.getByRole("toolbar", { name: "Section toolbar" })).getByRole(
      "button",
      { name: "Align right" },
    ),
  );
  return screen.findByRole(
    "alertdialog",
    { name: "This page was saved somewhere else" },
    { timeout: 4000 },
  );
};

it("autosaves the private draft and takes over the server's merge with a page saved elsewhere", async () => {
  const s = server({
    conflictOnce: true,
    merge: (body, stored) => mergedDraft(stored, body.fields),
  });
  const dialog = await editElsewhere(s.request);
  expect(dialog).toHaveTextContent("1 unsaved changes");
  expect(within(dialog).queryByRole("radio")).toBeNull();
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Merge both versions" }),
  );
  await screen.findByText("Your changes were merged with the newest version.");
  await waitFor(() => expect(s.saves).toHaveLength(1), { timeout: 4000 });
  const merges = s.request.mock.calls.filter(([path]) =>
    path.endsWith("/site/merge"),
  );
  // The server gets the version the draft started from; without it there is nothing to merge.
  expect((merges[0][1] as any).base).toMatchObject({
    revision: 4,
    fields: { title: { "en-GB": "Home" } },
  });
  const saved = s.saves[0];
  expect(saved.revision).toBe(5);
  const page = saved.fields as unknown as Page;
  expect(page.title["en-GB"]).toBe("Home (edited elsewhere)");
  expect(page.content.blocks[1].style).toEqual({ base: { align: "end" } });
});

it("shows both values where the draft and the saved page changed the same place and sends the choice to the server", async () => {
  const pointer = "/content/blocks/story/style/base/align";
  const s = server({
    conflictOnce: true,
    merge: (body, stored) => {
      const side = body.merge?.draft;
      const conflict = {
        pointer,
        kind: "changed",
        human: "center",
        ai: "end",
        accepted: side?.decisions[pointer] === "ai",
      };
      const draft = structuredClone(body.fields) as Page;
      if (!conflict.accepted)
        draft.content.blocks[1].style = { base: { align: "center" } };
      return {
        ...mergedDraft(stored, draft, [conflict]),
        open: side?.revision !== stored.revision,
      };
    },
  });
  const dialog = await editElsewhere(s.request);
  const place = within(dialog).getByRole("group", { name: /Appearance/ });
  expect(place).toHaveTextContent("Saved version");
  expect(place).toHaveTextContent("center");
  expect(place).toHaveTextContent("Your draft");
  expect(place).toHaveTextContent("end");
  const [saved, draft] = within(place).getAllByRole("radio");
  expect(saved).toBeChecked();
  fireEvent.click(draft);
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Merge both versions" }),
  );
  await waitFor(() => expect(s.saves).toHaveLength(1), { timeout: 4000 });
  const last = s.request.mock.calls
    .filter(([path]) => path.endsWith("/site/merge"))
    .at(-1)![1] as any;
  expect(last.merge).toEqual({
    draft: { revision: 5, decisions: { [pointer]: "ai" } },
  });
  expect(
    (s.saves[0].fields as unknown as Page).content.blocks[1].style,
  ).toEqual({ base: { align: "end" } });
});

/** The editor while the server applies a proposal that rewrites the story; `finish` lets it answer. */
async function whileApplying() {
  let finish!: () => void;
  const s = server({
    applying: new Promise((resolve) => (finish = resolve)),
    propose: (page) => {
      page.content.blocks[1].text["en-GB"] = "A calmer story";
      return page;
    },
    merge: (body, stored) => {
      const [mine] = (body.fields as Page).content.blocks;
      const [, ...theirs] = stored.content.blocks;
      return mergedDraft(stored, {
        ...stored,
        content: { blocks: [mine, ...theirs] },
      });
    },
  });
  await openHome(s.request);
  fireEvent.click(screen.getByRole("button", { name: "Agent" }));
  fireEvent.change(
    await screen.findByRole("textbox", {
      name: "What would you like to change?",
      hidden: true,
    }),
    { target: { value: "Calmer" } },
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Prepare a proposal", hidden: true }),
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Approve in sandbox",
      hidden: true,
    }),
  );
  await waitFor(() =>
    expect(s.request).toHaveBeenCalledWith(
      "/api/merchant/site/apply",
      expect.anything(),
    ),
  );
  return { ...s, finish: () => act(async () => finish()) };
}

it("keeps what a person types while a proposal is applied and saves both", async () => {
  const s = await whileApplying();
  fireEvent.click(section("hero"));
  const heading = within(section("hero")).getByRole("heading", {
    name: "Spring collection",
  });
  heading.textContent = "Typed meanwhile";
  fireEvent.blur(heading);
  await s.finish();
  const dialog = await screen.findByRole(
    "alertdialog",
    { name: "This page was saved somewhere else" },
    { timeout: 4000 },
  );
  expect(section("hero")).toHaveTextContent("Typed meanwhile");
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Merge both versions" }),
  );
  await waitFor(() => expect(s.saves).toHaveLength(1), { timeout: 4000 });
  const { blocks } = (s.saves[0].fields as unknown as Page).content;
  expect(blocks[0].text["en-GB"]).toBe("Typed meanwhile");
  expect(blocks[1].text["en-GB"]).toBe("A calmer story");
});

it("shows an applied proposal and keeps the section a person selected meanwhile", async () => {
  const s = await whileApplying();
  fireEvent.click(section("grid"));
  await s.finish();
  await waitFor(() =>
    expect(section("story")).toHaveTextContent("A calmer story"),
  );
  expect(section("grid")).toHaveClass("is-selected");
  expect(s.saves).toHaveLength(0);
});

it("keeps the same command semantics for stored pages and rejects a tampered command list atomically", () => {
  const page = shop();
  const list: Command[] = [
    { op: "setLink", target: "hero", link: { kind: "product", target: "bag" } },
    {
      op: "setStyle",
      target: "grid",
      breakpoint: "tablet",
      style: { columns: 2 },
    },
  ];
  const { page: next, inverses } = applyCommands(page, list);
  expect(next.content.blocks[0].link).toEqual({
    kind: "product",
    target: "bag",
  });
  expect(
    applyCommands(next, inverses).page.content.blocks[2].style,
  ).toBeUndefined();
  expect(() =>
    applyCommands(page, [
      ...list,
      {
        op: "setLink",
        target: "hero",
        link: { kind: "url", target: "javascript:alert(1)" },
      },
    ]),
  ).toThrow("invalidValue");
});
