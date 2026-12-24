/** Second-wave designer: quality checks with command fixes, reusable sections, style to all pages, image crop and focal point, agent variants, page creation, resumed review tasks with recorded decisions, keyboard map and side-by-side viewports. */
import {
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
import { checkPage, contrast } from "../studio/QualityPanel";
import { styleCommands, globalSlugFor } from "../studio/SectionPanel";
import { newBlock, newPage, pageFields, type Page } from "../model";

localStorage.setItem("veyndo.designer.coach.v1", "done");

function home(): Page {
  const page = {
    ...newPage("default", "en-GB", "Home"),
    id: "page_home",
    slug: "home",
    revision: 4,
  };
  page.content.blocks = [
    {
      ...newBlock("hero", "en-GB", "Spring collection"),
      id: "hero",
      image: "https://images.example/hero.jpg",
    },
    {
      ...newBlock("text", "en-GB", "Our story"),
      id: "story",
      style: { base: { tone: "muted", padding: 64 } },
    },
  ];
  return page;
}
function about(): Page {
  const page = {
    ...newPage("default", "en-GB", "About"),
    id: "page_about",
    slug: "about",
    revision: 2,
  };
  page.content.blocks = [
    { ...newBlock("text", "en-GB", "Who we are"), id: "who" },
    { ...newBlock("text", "en-GB", "Our values"), id: "values" },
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
      {
        id: "bag",
        name: "Canvas bag",
        price: 40,
        currency: "EUR",
        media: [
          { id: "m1", url: "/media/demo/fashion/bag.webp", view: "front" },
        ],
      },
    ],
  },
};
function server(
  extra: (path: string, body: Record<string, unknown>) => unknown = () =>
    undefined,
) {
  const pages = [home(), about()];
  const calls: { path: string; body: Record<string, unknown> }[] = [];
  const request = vi.fn(async (path: string, body?: unknown): Promise<any> => {
    const b = (body ?? {}) as Record<string, unknown>;
    calls.push({ path, body: b });
    const answer = extra(path, b);
    if (answer !== undefined) return answer;
    if (path.includes("/api/merchant/site/context")) return context;
    if (path.endsWith("editor_pages"))
      return { elements: structuredClone(pages), nextCursor: null };
    if (path.endsWith("save_page")) {
      const revision = (b.revision as number) + 1;
      const saved = { ...(b.fields as Page), id: b.id as string, revision };
      const at = pages.findIndex((p) => p.id === saved.id);
      if (at < 0) pages.push(saved);
      else pages[at] = saved;
      return { id: b.id, revision, fields: b.fields };
    }
    if (path === "/api/merchant/site/commands") {
      const page = pages.find((p) => p.id === b.id);
      if (!page) return { decided: true };
      return {
        id: page.id,
        revision: page.revision + 1,
        fields: page,
        applied: [],
      };
    }
    if (path === "/api/agent/tasks") return { tasks: [] };
    return { elements: [] };
  });
  return { request, calls, pages };
}
async function open(
  request: ReturnType<typeof server>["request"],
  rights: string[] = [],
) {
  render(
    <LocaleScope locale="en-GB">
      <ShopDesigner
        request={request}
        workspace="pro"
        rights={[
          "channels.manage",
          "channels.read",
          "assistant.use",
          "environments.read",
          "apps.read",
          ...rights,
        ]}
        sandbox
        onEnvironments={() => {}}
        onTest={() => {}}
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

it("finds accessibility, search and performance issues and fixes them with commands", async () => {
  const page = home();
  const issues = checkPage(
    page,
    { foreground: "#999999", background: "#ffffff" },
    "en-GB",
    "en-GB",
    1,
    (block) => block.kind,
  );
  expect(issues.map((i) => i.word)).toEqual(
    expect.arrayContaining(["contrastLow", "altMissing", "descriptionMissing"]),
  );
  expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 0);
  expect(issues.find((i) => i.word === "altMissing")!.fix).toEqual([
    {
      op: "setAlt",
      target: "hero",
      language: "en-GB",
      value: "Spring collection",
    },
  ]);
  const { request } = server();
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Quality" }));
  const panel = screen.getByRole("region", { name: "Accessibility" });
  expect(
    within(panel).getByText("Image without description: Spring collection"),
  ).toBeInTheDocument();
  fireEvent.click(within(panel).getByRole("button", { name: "Fix" }));
  expect(
    screen.getByRole("region", { name: "Accessibility" }),
  ).toHaveTextContent("No issues found");
  expect(
    screen.getByRole("button", { name: "New customer test" }),
  ).toBeInTheDocument();
});

it("turns a section into a reusable section, shows where it is used and detaches a copy", async () => {
  const { request, pages } = server();
  await open(request);
  fireEvent.click(section("story"));
  fireEvent.click(screen.getByRole("button", { name: "More section options" }));
  fireEvent.click(screen.getByRole("button", { name: "Make reusable" }));
  await waitFor(() =>
    expect(pages.some((p) => p.slug.startsWith("global-our-story-"))).toBe(
      true,
    ),
  );
  const shared = pages.find((p) => p.slug.startsWith("global-"))!;
  expect(shared.content.blocks[0]).toMatchObject({ id: "story", kind: "text" });
  const instance = document.querySelector<HTMLElement>(
    `section[data-global="${shared.slug}"]`,
  )!;
  expect(instance).toBeInTheDocument();
  expect(
    within(instance).getByRole("heading", { name: "Our story" }),
  ).toBeInTheDocument();
  expect(screen.getByText("Reusable section · on 1 pages")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "More section options" }));
  fireEvent.click(screen.getByRole("button", { name: "Detach a copy" }));
  expect(document.querySelector("section[data-global]")).toBeNull();
  expect(globalSlugFor("Ünser Laden!")).toMatch(
    /^global-unser-laden-[0-9a-f]{4}$/,
  );
});

it("applies a section's style to the same kind of sections on all other pages through the command operation", async () => {
  const source = home().content.blocks[1];
  expect(styleCommands(source, about())).toEqual([
    {
      op: "setStyle",
      target: "who",
      breakpoint: "base",
      style: { tone: "muted", padding: 64 },
    },
    {
      op: "setStyle",
      target: "values",
      breakpoint: "base",
      style: { tone: "muted", padding: 64 },
    },
  ]);
  const { request, calls } = server();
  await open(request);
  fireEvent.click(section("story"));
  fireEvent.click(screen.getByRole("button", { name: "More section options" }));
  fireEvent.click(
    screen.getByRole("button", { name: "Apply this style to all pages" }),
  );
  expect(
    screen.getByText(/2 matching sections on 1 other pages/),
  ).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Apply to 1 pages" }));
  await screen.findByText("Style applied to 1 pages as private drafts.");
  const sent = calls.find((c) => c.path === "/api/merchant/site/commands")!;
  expect(sent.body).toMatchObject({ id: "page_about", revision: 2 });
  expect((sent.body.commands as unknown[]).length).toBe(2);
});

it("crops an image per viewport with a keyboard-movable focal point and the media library", async () => {
  const { request } = server();
  await open(request);
  fireEvent.click(section("hero"));
  fireEvent.click(
    within(screen.getByRole("toolbar", { name: "Section toolbar" })).getByRole(
      "button",
      { name: "Image" },
    ),
  );
  const panel = screen.getByRole("group", { name: "Image" });
  fireEvent.click(within(panel).getByRole("button", { name: "Canvas bag" }));
  fireEvent.change(within(panel).getByRole("combobox", { name: "Crop" }), {
    target: { value: "wide" },
  });
  const focal = within(panel).getByRole("button", { name: /Focal point/ });
  fireEvent.keyDown(focal, { key: "ArrowLeft", shiftKey: true });
  fireEvent.keyDown(focal, { key: "ArrowUp", shiftKey: true });
  fireEvent.click(within(panel).getByRole("button", { name: "Apply" }));
  expect(section("hero")).toHaveAttribute("data-crop");
  expect(section("hero").style.getPropertyValue("--ratio-b")).toBe("16 / 9");
  expect(section("hero").style.getPropertyValue("--fx-b")).toBe("40%");
  expect(section("hero").querySelector("figure img")).toHaveAttribute(
    "src",
    "/media/demo/fashion/bag.webp",
  );
});

it("shows agent variants side by side, uses one and declines the others on their review tasks", async () => {
  const option = (n: number, text: string) => ({
    taskId: `task_${n}`,
    summary: `Option ${n} summary`,
    changes: [
      {
        id: "change_1",
        command: {
          op: "setText",
          target: "hero",
          language: "en-GB",
          value: text,
        },
        reason: "Shorter",
      },
    ],
    refused: [],
  });
  const { request, calls } = server((path) =>
    path === "/api/merchant/site/edit"
      ? {
          revision: 4,
          alternatives: [
            option(1, "Spring"),
            option(2, "New season"),
            option(3, "Fresh"),
          ],
        }
      : undefined,
  );
  await open(request);
  fireEvent.click(section("hero"));
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  fireEvent.change(screen.getByRole("combobox", { name: "Options" }), {
    target: { value: "3" },
  });
  fireEvent.change(screen.getByRole("textbox", { name: "Your instruction" }), {
    target: { value: "Show me 3 hero options" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  const variants = await screen.findByRole("region", { name: "Options" });
  expect(within(variants).getAllByRole("article")).toHaveLength(3);
  expect(
    calls.find((c) => c.path === "/api/merchant/site/edit")!.body,
  ).toMatchObject({ variants: 3, mode: "edit" });
  fireEvent.click(
    within(variants).getByRole("button", {
      name: "Use this option · Option 2",
    }),
  );
  expect(
    within(section("hero")).getByRole("heading", { name: "New season" }),
  ).toBeInTheDocument();
  const declined = calls
    .filter((c) => c.path === "/api/merchant/site/commands")
    .map((c) => c.body.taskId);
  expect(declined.sort()).toEqual(["task_1", "task_3"]);
  // Accepting the chosen option records the decision on its own task.
  fireEvent.click(screen.getByRole("button", { name: "Accept all" }));
  await waitFor(() =>
    expect(
      calls.some(
        (c) =>
          c.body.taskId === "task_2" &&
          (c.body.decision as { accepted: string[] }).accepted[0] ===
            "change_1",
      ),
    ).toBe(true),
  );
});

it("resumes stored agent edits after a reload and creates a new page with the agent", async () => {
  const stored = {
    id: "task_9",
    applied: false,
    preview: {
      source: "site.designer",
      kind: "commands",
      page: home().id,
      revision: 4,
      changes: [
        {
          id: "change_1",
          command: {
            op: "setText",
            target: "story",
            language: "en-GB",
            value: "Made by hand",
          },
          reason: "Clearer",
        },
      ],
    },
  };
  const { request, calls, pages } = server((path, body) =>
    path === "/api/agent/tasks"
      ? { tasks: [stored] }
      : path === "/api/merchant/site/edit"
        ? {
            revision: body.revision,
            taskId: "task_new",
            summary: "Winter sale page",
            changes: [
              {
                id: "change_1",
                command: {
                  op: "insertSection",
                  at: 0,
                  block: {
                    id: "sale_hero",
                    kind: "hero",
                    text: { "en-GB": "Winter sale" },
                  },
                },
                reason: "Lead with the offer",
              },
            ],
            refused: [],
          }
        : undefined,
  );
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Resume one agent change from before",
    }),
  );
  expect(
    within(section("story")).getByRole("heading", { name: "Made by hand" }),
  ).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Reject all" }));
  await waitFor(() =>
    expect(calls.some((c) => c.body.taskId === "task_9")).toBe(true),
  );
  // A complete page: new private record first, then the agent fills it.
  fireEvent.click(
    screen.getByRole("radio", { name: "New page with the agent" }),
  );
  fireEvent.change(screen.getByRole("textbox", { name: "Page name" }), {
    target: { value: "Winter sale" },
  });
  fireEvent.change(screen.getByRole("textbox", { name: "Your instruction" }), {
    target: { value: "Build a landing page for our winter sale" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() => expect(section("sale_hero")).toBeInTheDocument());
  const created = pages.find((p) => p.title["en-GB"] === "Winter sale")!;
  expect(created).toMatchObject({ kind: "landing", revision: 1 });
  expect(
    calls.find((c) => c.path === "/api/merchant/site/edit")!.body,
  ).toMatchObject({ id: created.id, mode: "create", selection: [] });
});

it("opens the keyboard map with ? and shows all viewports side by side", async () => {
  const { request } = server();
  await open(request);
  fireEvent.keyDown(window, { key: "?" });
  const map = screen.getByRole("dialog", { name: "Keyboard shortcuts" });
  expect(within(map).getByText("Command palette")).toBeInTheDocument();
  fireEvent.click(within(map).getByRole("button", { name: "Close" }));
  expect(
    screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Side by side" }));
  expect(screen.getAllByTestId("actual-storefront")).toHaveLength(3);
});

it("merges agent changes made for an earlier version through the server and tracks only what they add", async () => {
  const command = {
    op: "setText",
    target: "story",
    language: "en-GB",
    value: "Made by hand",
  };
  const pointer = "/content/blocks/story/text/en-GB";
  const { request, calls, pages } = server((path, body) => {
    if (path === "/api/agent/tasks")
      return {
        tasks: [
          {
            id: "task_9",
            applied: false,
            preview: {
              source: "site.designer",
              kind: "commands",
              page: home().id,
              revision: 3,
              changes: [{ id: "change_1", command, reason: "Clearer" }],
            },
          },
        ],
      };
    if (path !== "/api/agent/tasks/task_9/merge") return undefined;
    const side = (body.merge as any)?.app;
    const accepted = side?.decisions[pointer] === "ai";
    const page = structuredClone(pages[0]);
    if (accepted)
      page.content.blocks.find((b) => b.id === "story")!.text["en-GB"] =
        command.value;
    return {
      documents: [
        {
          key: "app",
          kind: "page",
          id: page.id,
          started: 3,
          revision: page.revision,
          document: pageFields(page),
          conflicts: [
            {
              pointer,
              kind: "changed",
              human: "Our story",
              ai: command.value,
              accepted,
            },
          ],
          protected: [],
          open: side?.revision !== page.revision,
        },
      ],
    };
  });
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Merge one agent change made for an earlier version",
    }),
  );
  // Nothing replaces the person's heading before they decide.
  const place = await screen.findByRole("group", { name: /Text/ });
  expect(
    within(section("story")).queryByRole("heading", { name: command.value }),
  ).toBeNull();
  fireEvent.click(within(place).getAllByRole("radio")[1]);
  fireEvent.click(
    screen.getByRole("button", { name: "Apply with these choices" }),
  );
  await waitFor(() =>
    expect(
      within(section("story")).getByRole("heading", { name: command.value }),
    ).toBeInTheDocument(),
  );
  const tracked = screen.getByRole("region", { name: /Tracked changes/ });
  expect(within(tracked).getByText("Clearer")).toBeInTheDocument();
  fireEvent.click(within(tracked).getByRole("button", { name: "Accept all" }));
  await waitFor(() =>
    expect(
      calls.find((c) => c.path === "/api/merchant/site/commands")?.body,
    ).toEqual({
      taskId: "task_9",
      decision: { accepted: ["change_1"], rejected: [] },
    }),
  );
});
