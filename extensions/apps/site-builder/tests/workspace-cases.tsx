/** Graphical insertion and shared agent controls exercise the same native editor state. */
import {
  act,
  render as testingRender,
  screen,
  fireEvent,
  waitFor,
  within,
  expect,
  it,
  vi,
} from "../../../../frontend/tests/unit/package-test-support";
import { useState, type ReactNode } from "react";
import { LocaleScope } from "../../../../frontend/src/shared/i18n/i18n";
const render = (ui: ReactNode) =>
  testingRender(<LocaleScope locale="en-GB">{ui}</LocaleScope>);
import BlockPalette from "../studio/BlockPalette";
import ShopDesigner, { type DesignProposalInput } from "../studio/ShopDesigner";
import { proposalSection } from "../studio/useGlassProposal";
import DesignAgent from "../studio/DesignAgent";
import { newPage, pageFields, type Page } from "../model";
import type { AppSurface } from "../../../../frontend/src/shared/apps/AppSurfaces";
const app: AppSurface = {
  app: "care",
  version: "1.1.0",
  mainLocale: "de-DE",
  surface: {
    id: "advice",
    location: "storefront.block",
    label: { "de-DE": "Pflegewissen" },
    actions: ["read"],
  },
};
it("inserts graphical built-in and app elements with stable app references", () => {
  const insert = vi.fn();
  render(<BlockPalette elements={[app]} disabled={false} onAdd={insert} />);
  const hero = screen.getByRole("button", { name: /Hero/ });
  expect(hero.querySelector("svg.designer-block-art")).not.toBeNull();
  fireEvent.click(hero);
  expect(insert.mock.calls[0][0]).toMatchObject({ kind: "hero" });
  fireEvent.click(screen.getByRole("button", { name: /Pflegewissen/ }));
  expect(insert.mock.calls[1][0]).toMatchObject({
    kind: "app",
    extension: { app: "care", surface: "advice" },
  });
  fireEvent.change(screen.getByRole("searchbox"), {
    target: { value: "Pflege" },
  });
  expect(screen.queryByRole("button", { name: /Hero/ })).toBeNull();
});
it("keeps only the groups with a matching element while searching and says when nothing matches", () => {
  render(<BlockPalette elements={[app]} disabled={false} onAdd={vi.fn()} />);
  const headings = () => screen.queryAllByRole("heading", { level: 3 });
  expect(headings().length).toBeGreaterThan(2);
  const field = screen.getByRole("searchbox");
  fireEvent.change(field, { target: { value: "Pflege" } });
  expect(headings()).toHaveLength(1);
  expect(screen.queryByRole("status")).toBeNull();
  fireEvent.change(field, { target: { value: "zzz" } });
  expect(headings()).toHaveLength(0);
  expect(screen.getByRole("status")).toHaveTextContent(
    "No element matches your search.",
  );
});
it("disables insertion for a read-only caller", () => {
  render(<BlockPalette elements={[app]} disabled onAdd={vi.fn()} />);
  expect(screen.getByRole("button", { name: /Pflegewissen/ })).toBeDisabled();
});
const home = {
  ...newPage("default", "en-GB", "Shop"),
  revision: 3,
  slug: "home",
};
const context = {
  channels: [{ id: "default", data: { name: { "en-GB": "Main" } } }],
  mainLocale: "en-GB",
  locales: ["en-GB"],
  installed: ["site_builder", "site_forms"],
  catalogue: { elements: [] },
  elements: [app],
};
it("keeps the prompt while switching between elements and agent modes", async () => {
  const request = vi.fn(async (path: string) =>
    path.includes("/context") ? context : { elements: [home] },
  );
  render(
    <ShopDesigner
      request={request}
      workspace="one"
      rights={["channels.read", "channels.manage", "assistant.use"]}
      sandbox
      onEnvironments={() => {}}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Open editor: Home" }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Properties" }));
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  fireEvent.change(
    screen.getByRole("textbox", { name: "What would you like to change?" }),
    { target: { value: "Make the hero airy" } },
  );
  fireEvent.click(screen.getByRole("tab", { name: "Elements" }));
  expect(screen.getByRole("button", { name: /Pflegewissen/ })).toBeVisible();
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  expect(
    screen.getByRole("textbox", { name: "What would you like to change?" }),
  ).toHaveValue("Make the hero airy");
  fireEvent.click(screen.getByRole("tab", { name: "Edit" }));
  expect(
    screen.queryByRole("textbox", { name: "What would you like to change?" }),
  ).toBeNull();
});
it("opens the design alternatives with the first click and keeps them open while somebody works in them", async () => {
  const request = vi.fn(async (path: string) =>
    path.includes("/context") ? context : { elements: [home] },
  );
  render(
    <ShopDesigner
      request={request}
      workspace="one"
      rights={["channels.read", "channels.manage", "assistant.use"]}
      sandbox
      onEnvironments={() => {}}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Open editor: Home" }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Properties" }));
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  const summary = screen.getByText("Design alternatives"),
    details = summary.closest("details")!;
  expect(details).not.toHaveAttribute("open");
  fireEvent.click(summary);
  expect(details).toHaveAttribute("open");
  fireEvent.focus(
    screen.getByRole("textbox", { name: "Reference URLs (one per line)" }),
  );
  fireEvent.click(screen.getByRole("tab", { name: "Edit" }));
  fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
  expect(details).toHaveAttribute("open");
  fireEvent.click(summary);
  expect(details).not.toHaveAttribute("open");
});
it("saves the native baseline before exporting a coding-agent task without applying it", async () => {
  const prepare = vi.fn(async () => home),
    request = vi.fn(async () => ({
      resultTemplate: { id: home.id, revision: 3 },
    }));
  render(
    <DesignAgent
      request={request}
      page={home}
      selected=""
      disabled={false}
      onPreview={vi.fn()}
      onApplied={vi.fn()}
      onPrepare={prepare}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Codex" }));
  fireEvent.change(
    screen.getByRole("textbox", { name: "What would you like to change?" }),
    { target: { value: "Improve layout" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare agent task" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/site/task",
      expect.objectContaining({ id: home.id, revision: 3, agent: "codex" }),
    ),
  );
  expect(prepare).toHaveBeenCalledOnce();
  expect(
    screen.getByRole("heading", { name: "Task for your coding agent" }),
  ).toBeVisible();
  expect(request.mock.calls).toHaveLength(1);
});

const twoSections = {
  ...home,
  content: {
    blocks: [
      { ...home.content.blocks[0], id: "opening", kind: "hero" as const },
      {
        ...home.content.blocks[0],
        id: "story",
        kind: "text" as const,
        text: { "en-GB": "Our story" },
      },
    ],
  },
};
const openProposal = (
  proposal: DesignProposalInput,
  consumed = vi.fn(),
  page: Page = twoSections,
) => {
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path.includes("/context")) return context;
    if (path === "/api/merchant/site/plan")
      return { interpretation: "Plan", sources: [], variants: [], body };
    return { elements: [page] };
  });
  render(
    <ShopDesigner
      request={request}
      workspace="glass"
      rights={["channels.read", "channels.manage", "assistant.use"]}
      sandbox
      onEnvironments={() => {}}
      initialProposal={proposal}
      onProposalConsumed={consumed}
    />,
  );
  return { request, consumed };
};
const promptBox = () =>
  screen.getByRole("textbox", { name: "What would you like to change?" });
const sentPlan = (request: ReturnType<typeof vi.fn>) =>
  request.mock.calls.find(
    ([path]) => path === "/api/merchant/site/plan",
  )?.[1] as Record<string, unknown> | undefined;

it("binds a Glass proposal to the section it names and sends that section as the target, not as prompt text", async () => {
  const { request, consumed } = openProposal({
    region: "headline",
    instruction: "Tighten hero card spacing",
    activeDigest: "art-42",
  });
  const notice = await screen.findByRole("region", {
    name: "Request from the generated page",
  });
  expect(notice).toHaveAttribute("data-target", "section");
  expect(notice).toHaveTextContent("Applies to the section “Shop”.");
  await waitFor(() =>
    expect(promptBox()).toHaveValue("Tighten hero card spacing"),
  );
  expect(screen.getByRole("combobox", { name: "Work on" })).toHaveValue(
    "selected",
  );
  expect(consumed).toHaveBeenCalledOnce();
  expect(sentPlan(request)).toBeUndefined();
  fireEvent.click(screen.getByRole("button", { name: "Prepare a proposal" }));
  await waitFor(() =>
    expect(sentPlan(request)).toMatchObject({
      id: home.id,
      selected: "opening",
      instruction: "Tighten hero card spacing",
      style: false,
      content: true,
    }),
  );
});

it("sends a request started in the moment its section was chosen, and drops the answer once another is", async () => {
  let choose = (_: string) => {};
  let answer = (_: unknown) => {};
  const request = vi.fn(
    (_path: string, _body?: unknown) =>
      new Promise((resolve) => (answer = resolve)),
  );
  const page = { ...twoSections };
  function Agent() {
    const [selected, setSelected] = useState("");
    choose = setSelected;
    return (
      <DesignAgent
        request={request}
        page={page}
        selected={selected}
        disabled={false}
        onPreview={() => {}}
        onApplied={async () => {}}
        onPrepare={async () => page}
      />
    );
  }
  render(<Agent />);
  fireEvent.change(promptBox(), { target: { value: "Shorten this" } });
  const send = screen.getByRole("button", { name: "Prepare a proposal" });
  // The click lands after the choice is painted and before React runs the effects of that paint.
  const clicked = new Promise<void>((resolve) => {
    const painted = new MutationObserver(() => {
      const scope = screen.queryByRole<HTMLSelectElement>("combobox", {
        name: "Work on",
      });
      if (scope?.value !== "selected") return;
      painted.disconnect();
      send.click();
      resolve();
    });
    painted.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
    });
  });
  const react = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
  react.IS_REACT_ACT_ENVIRONMENT = false;
  try {
    choose("story");
    await clicked;
  } finally {
    react.IS_REACT_ACT_ENVIRONMENT = true;
  }
  await waitFor(() =>
    expect(sentPlan(request)).toMatchObject({ selected: "story" }),
  );
  act(() => choose("opening"));
  await act(async () =>
    answer({ interpretation: "For the story", sources: [], variants: [] }),
  );
  expect(screen.queryByText("For the story")).toBeNull();
  expect(send).toBeEnabled();
});

it("asks for the section when the page does not have it, instead of changing the whole page", async () => {
  const { request } = openProposal({
    region: "pricing",
    instruction: "Show three tiers",
  });
  const notice = await screen.findByRole("region", {
    name: "Request from the generated page",
  });
  expect(notice).toHaveAttribute("data-target", "choose");
  expect(notice).toHaveTextContent(
    "The section “pricing” is not on this page.",
  );
  const send = screen.getByRole("button", { name: "Prepare a proposal" });
  expect(send).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "Use the whole page" }));
  expect(notice).toHaveTextContent("Applies to the whole page.");
  expect(send).toBeEnabled();
  fireEvent.click(send);
  await waitFor(() =>
    expect(sentPlan(request)).toMatchObject({
      selected: "",
      instruction: "Show three tiers",
    }),
  );
});

it("prefers the section a proposal names by ID and reports a replaced generated page", async () => {
  openProposal({
    region: "headline",
    block: "story",
    instruction: "Shorten this",
    activeDigest: "art-1",
    isCurrent: async () => false,
  });
  const notice = await screen.findByRole("region", {
    name: "Request from the generated page",
  });
  expect(notice).toHaveTextContent("Applies to the section “Our story”.");
  expect(
    await screen.findByText(/The generated page has changed since/),
  ).toBeVisible();
});

it("does not pick one of several equal sections for a region", () => {
  const block = twoSections.content.blocks[0];
  const page = {
    ...twoSections,
    content: { blocks: [block, { ...block, id: "second" }] },
  };
  expect(proposalSection(page, { region: "hero" })).toBeFalsy();
  expect(proposalSection(page, { region: "second" })).toBe("second");
  expect(proposalSection(page, { region: "hero", block: "gone" })).toBeFalsy();
  const nested = {
    ...twoSections,
    content: {
      blocks: [
        {
          ...block,
          id: "row",
          kind: "columns" as const,
          cells: [{ id: "left", blocks: [{ ...block, id: "inner" }] }],
        },
      ],
    },
  };
  expect(proposalSection(nested, { region: "x", block: "inner" })).toBe("row");
});

it("targets the selected section by default and keeps an explicit whole-page choice until selection changes", async () => {
  const request = vi.fn(async () => ({ resultTemplate: {} }));
  const page = {
    ...home,
    content: {
      blocks: [
        home.content.blocks[0],
        { ...home.content.blocks[0], id: "other" },
      ],
    },
  };
  const props = {
    request,
    page,
    selected: page.content.blocks[0].id,
    disabled: false,
    onPreview: vi.fn(),
    onApplied: vi.fn(),
    onPrepare: vi.fn(async () => page),
  };
  const ui = render(<DesignAgent {...props} />);
  expect(screen.getByRole("combobox", { name: "Work on" })).toHaveValue(
    "selected",
  );
  expect(screen.getByRole("checkbox", { name: "Content" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "Style" })).toBeDisabled();
  expect(
    screen.getByText(/Colors, typography and spacing apply to the whole page/),
  ).toBeVisible();
  fireEvent.change(screen.getByRole("combobox", { name: "Work on" }), {
    target: { value: "page" },
  });
  ui.rerender(
    <LocaleScope locale="en-GB">
      <DesignAgent {...props} page={{ ...page, revision: 4 }} />
    </LocaleScope>,
  );
  expect(screen.getByRole("combobox", { name: "Work on" })).toHaveValue("page");
  ui.rerender(
    <LocaleScope locale="en-GB">
      <DesignAgent {...props} selected="other" />
    </LocaleScope>,
  );
  await waitFor(() =>
    expect(screen.getByRole("combobox", { name: "Work on" })).toHaveValue(
      "selected",
    ),
  );
  fireEvent.click(screen.getByRole("button", { name: "Codex" }));
  fireEvent.change(
    screen.getByRole("textbox", { name: "What would you like to change?" }),
    { target: { value: "Make this section clearer" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare agent task" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/site/task",
      expect.objectContaining({ selected: "other", agent: "codex" }),
    ),
  );
});

it("moves and deletes blocks on the actual canvas with native undo and without saving", async () => {
  const page = {
    ...home,
    content: {
      blocks: [
        home.content.blocks[0],
        {
          ...home.content.blocks[0],
          id: "second",
          text: { "en-GB": "Second section" },
        },
      ],
    },
  };
  const request = vi.fn(async (path: string) =>
    path.includes("/context") ? context : { elements: [page] },
  );
  render(
    <ShopDesigner
      request={request}
      workspace="canvas-tools"
      rights={["channels.manage"]}
      sandbox
      onEnvironments={() => {}}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Open editor: Home" }),
  );
  const first =
    // A section is named by its own text; the element kind is only the fallback.
    (
      await screen.findAllByRole("group", { name: "Element controls: Shop" })
    )[0];
  fireEvent.click(first.querySelector('[aria-label="Move down"]')!);
  expect(
    [...document.querySelectorAll("[data-block-id]")].map((e) =>
      e.getAttribute("data-block-id"),
    ),
  ).toEqual(["second", home.content.blocks[0].id]);
  fireEvent.click(first.querySelector('[aria-label="Remove element"]')!);
  expect(document.querySelectorAll("[data-block-id]")).toHaveLength(1);
  fireEvent.click(
    document.querySelector('.designer-preview-bar [aria-label="Undo"]')!,
  );
  expect(document.querySelectorAll("[data-block-id]")).toHaveLength(2);
  expect(
    request.mock.calls.every(([path]) => !path.includes("save_page")),
  ).toBe(true);
});

it("submits visible URL references through the existing native planner and preserves copy by default", async () => {
  const request = vi.fn(async () => ({
    interpretation: "Source analysis",
    sources: [{ url: "https://reference.example/shop", status: "partial" }],
    variants: [{ taskId: "review-1", fields: home, summary: "Airy" }],
  }));
  render(
    <DesignAgent
      request={request}
      page={home}
      selected=""
      disabled={false}
      onPreview={vi.fn()}
      onApplied={vi.fn()}
      onPrepare={async () => home}
    />,
  );
  expect(
    screen.getByRole("region", { name: "Start with a design you like" }),
  ).toBeVisible();
  fireEvent.change(
    screen.getByRole("textbox", { name: "Reference URLs (one per line)" }),
    { target: { value: "https://reference.example/shop" } },
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Use this design brief" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare a proposal" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/site/plan",
      expect.objectContaining({
        id: home.id,
        revision: 3,
        urls: ["https://reference.example/shop"],
        style: true,
        structure: true,
        content: false,
      }),
    ),
  );
  expect(await screen.findByText("Source analysis")).toBeVisible();
  expect(request).toHaveBeenCalledOnce();
});

it("names protected sections a new design left unchanged and does not start on a protected one", async () => {
  const id = home.content.blocks[0].id;
  const page: Page = {
    ...home,
    content: { blocks: [{ ...home.content.blocks[0], protected: true }] },
  };
  const request = vi.fn(async () => ({
    interpretation: "New design",
    sources: [],
    variants: [
      { taskId: "review-1", fields: page, summary: "Airy", protected: [id] },
      { taskId: "review-2", fields: page, summary: "Dense", protected: [] },
    ],
  }));
  const props = {
    request,
    page,
    disabled: false,
    onPreview: vi.fn(),
    onApplied: vi.fn(),
    onPrepare: async () => page,
  };
  const ui = render(<DesignAgent {...props} selected={id} />);
  fireEvent.change(
    screen.getByRole("textbox", { name: "What would you like to change?" }),
    { target: { value: "Redesign it" } },
  );
  expect(screen.getByText(/is protected from AI changes/)).toBeVisible();
  expect(
    screen.getByRole("button", { name: "Prepare a proposal" }),
  ).toBeDisabled();
  ui.rerender(
    <LocaleScope locale="en-GB">
      <DesignAgent {...props} selected="" />
    </LocaleScope>,
  );
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Prepare a proposal" }),
    ).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare a proposal" }));
  expect(await screen.findByText("Airy")).toBeVisible();
  expect(screen.getAllByText(/^Protected and left unchanged:/)).toHaveLength(1);
});

it("rejects invalid reference URLs before saving or sending a model request", async () => {
  const request = vi.fn(),
    prepare = vi.fn(async () => home);
  render(
    <DesignAgent
      request={request}
      page={home}
      selected=""
      disabled={false}
      onPreview={vi.fn()}
      onApplied={vi.fn()}
      onPrepare={prepare}
    />,
  );
  fireEvent.change(
    screen.getByRole("textbox", { name: "Reference URLs (one per line)" }),
    { target: { value: "https://secret:password@example.test" } },
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Use this design brief" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare a proposal" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "HTTPS URLs without credentials",
  );
  expect(request).not.toHaveBeenCalled();
  expect(prepare).not.toHaveBeenCalled();
});

const heading = "/content/blocks/opening/text/en-GB";
/** A proposal for the opening section while a person renames it: the server merges, the panel only shows its answer. */
function overtaken(conflict: boolean) {
  let finish!: (value: unknown) => void;
  const edited: Page = {
    ...twoSections,
    revision: 4,
    content: {
      blocks: twoSections.content.blocks.map((block, i) =>
        i ? block : { ...block, text: { "en-GB": "Written by a person" } },
      ),
    },
  };
  const proposed = {
    ...pageFields(twoSections),
    theme: { ...twoSections.theme, accent: "#123456" },
  };
  const answer = (body: any) => {
    const side = body?.merge?.app;
    const accepted = side?.decisions[heading] === "ai";
    return {
      key: "app",
      kind: "page",
      id: home.id,
      started: 3,
      revision: 4,
      document: {
        ...pageFields(edited),
        theme: proposed.theme,
      },
      conflicts: conflict
        ? [
            {
              pointer: heading,
              kind: "changed",
              human: "Written by a person",
              ai: "Written by the AI",
              accepted,
            },
          ]
        : [],
      protected: [],
      open: conflict && side?.revision !== 4,
    };
  };
  const request = vi.fn(async (path: string, body?: any): Promise<any> => {
    if (path === "/api/merchant/site/plan")
      return new Promise((resolve) => (finish = resolve));
    if (path === "/api/agent/tasks/review-1/merge")
      return { documents: [answer(body)] };
    if (path === "/api/merchant/site/apply") {
      const met = answer(body);
      if (met.open)
        throw Object.assign(new Error("Both sides changed the same place"), {
          status: 409,
          documents: [{ ...met, document: undefined }],
        });
      return { applied: true, merged: [{ ...met, document: undefined }] };
    }
    throw new Error("Unexpected request: " + path);
  });
  const preview = vi.fn(),
    applied = vi.fn(async () => {});
  let page: Page = twoSections;
  const agent = () => (
    <LocaleScope locale="en-GB">
      <DesignAgent
        request={request}
        page={page}
        selected="opening"
        disabled={false}
        onPreview={preview}
        onApplied={applied}
        onPrepare={async () => page}
      />
    </LocaleScope>
  );
  const view = testingRender(agent());
  return {
    request,
    preview,
    applied,
    ask: async () => {
      fireEvent.change(promptBox(), { target: { value: "Fresher colour" } });
      fireEvent.click(
        screen.getByRole("button", { name: "Prepare a proposal" }),
      );
      await waitFor(() => expect(request).toHaveBeenCalled());
    },
    rename: () => {
      page = edited;
      view.rerender(agent());
    },
    answer: () =>
      act(async () =>
        finish({
          interpretation: "A fresher opening",
          sources: [],
          variants: [
            { taskId: "review-1", fields: proposed, summary: "Fresh" },
          ],
        }),
      ),
  };
}
const sent = (request: ReturnType<typeof vi.fn>, path: string) =>
  request.mock.calls.filter(([p]) => p === path).map(([, body]) => body);

it("keeps a proposal when a person edits the page meanwhile and previews the server's merge of both", async () => {
  const o = overtaken(false);
  await o.ask();
  o.rename();
  await o.answer();
  expect(await screen.findByText("Fresh")).toBeVisible();
  expect(screen.getByText(/Your changes stay, the proposal is/)).toBeVisible();
  fireEvent.click(screen.getByRole("button", { name: "Proposed design 1" }));
  await waitFor(() =>
    expect(o.preview).toHaveBeenLastCalledWith(
      expect.objectContaining({ revision: 4 }),
    ),
  );
  const shown = o.preview.mock.calls.at(-1)![0] as Page;
  expect(shown.content.blocks[0].text["en-GB"]).toBe("Written by a person");
  expect(shown.theme.accent).toBe("#123456");
  fireEvent.click(screen.getByRole("button", { name: "Approve in sandbox" }));
  await waitFor(() => expect(o.applied).toHaveBeenCalledOnce());
  expect(
    screen.getByText(/Your changes stay, the proposal is/),
  ).toBeInTheDocument();
});

it("waits for the person where the proposal and their edit changed the same heading", async () => {
  const o = overtaken(true);
  await o.ask();
  await o.answer();
  o.rename();
  fireEvent.click(
    await screen.findByRole("button", { name: "Approve in sandbox" }),
  );
  // The server refused; both headings are shown and the person's one is selected.
  const place = await screen.findByRole("group", { name: /Sections.*Text/ });
  expect(place).toHaveTextContent("Written by a person");
  expect(place).toHaveTextContent("Written by the AI");
  expect(o.applied).not.toHaveBeenCalled();
  const [mine, ai] = within(place).getAllByRole("radio");
  expect(mine).toBeChecked();
  fireEvent.click(ai);
  fireEvent.click(
    screen.getByRole("button", { name: "Apply with these choices" }),
  );
  await waitFor(() => expect(o.applied).toHaveBeenCalledOnce());
  expect(sent(o.request, "/api/merchant/site/apply")).toEqual([
    { taskId: "review-1", approve: true, merge: undefined },
    {
      taskId: "review-1",
      approve: true,
      merge: { app: { revision: 4, decisions: { [heading]: "ai" } } },
    },
  ]);
});
