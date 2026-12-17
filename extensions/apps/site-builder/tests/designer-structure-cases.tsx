/** Third-wave designer: nested column grids from the layers panel, page image uploads, named versions, simulated-shopper findings pinned to sections with command fixes, and A/B page tests prepared through the experiments owner. */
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
import { newBlock, newPage, type Page } from "../model";
import type { SiteProduct } from "../Renderer";
import {
  attackFindings,
  findingsBySection,
  journeyFindings,
  pageFindings,
} from "../studio/shopper-findings";
import { variantSlug } from "../studio/ExperimentPanel";
import { mediaSrc } from "../site-media";
import { admissible } from "../studio/usePageMedia";

localStorage.setItem("veyndo.designer.coach.v1", "done");

const catalogue: SiteProduct[] = [
  { id: "bag", name: "Canvas bag", price: 40, stock: 3, media: [] },
  { id: "coat", name: "Wool coat", price: 190, stock: 0, media: [] },
];
function home(): Page {
  const page = {
    ...newPage("default", "en-GB", "Home"),
    id: "page_home",
    slug: "home",
    status: "published" as const,
    revision: 4,
  };
  page.content.blocks = [
    { ...newBlock("hero", "en-GB", "Spring collection"), id: "hero" },
    { ...newBlock("text", "en-GB", "Our story"), id: "story" },
    { ...newBlock("text", "en-GB", "Our values"), id: "values" },
    {
      ...newBlock("products", "en-GB", "Picks"),
      id: "picks",
      productMode: "selected",
      products: ["bag", "coat"],
    },
  ];
  return page;
}
const text = (map?: Record<string, string | null | undefined>) =>
  map?.["en-GB"] ?? "";

it("walks the draft like a shopper: broken links, dead ends and products that cannot be bought, each with a command fix", () => {
  const page = home();
  page.content.blocks[1].link = { kind: "page", target: "sale" };
  page.content.blocks.push({
    ...newBlock("products", "en-GB", "Empty"),
    id: "empty",
    productMode: "selected",
    products: [],
  });
  const found = pageFindings(page, [page], catalogue, text);
  expect(found.map((f) => [f.word, f.targets])).toEqual([
    ["findingBrokenLink", ["story"]],
    ["findingProductsUnavailable", ["picks"]],
    ["findingEmptyProducts", ["empty"]],
  ]);
  expect(found[0].fix).toEqual([
    { op: "setLink", target: "story", link: null },
  ]);
  expect(found[1].fix).toEqual([
    { op: "setProducts", target: "picks", mode: "selected", products: ["bag"] },
  ]);
  expect(found[2].fix).toEqual([
    { op: "setProducts", target: "empty", mode: "all", products: [] },
  ]);
  // A hero whose fallback product is sold out ends the visit; the fix links the first buyable product.
  page.content.blocks[0].productMode = "selected";
  page.content.blocks[0].products = ["coat"];
  const hero = pageFindings(page, [page], catalogue, text).find(
    (f) => f.targets[0] === "hero",
  )!;
  expect(hero.word).toBe("findingNoButton");
  expect(hero.fix).toEqual([
    { op: "setLink", target: "hero", link: { kind: "product", target: "bag" } },
  ]);
  expect(findingsBySection(found)).toEqual({ story: 1, picks: 1, empty: 1 });
});

it("pins breached attack probes and stopped customer runs to the sections that sell the product", () => {
  const page = home();
  const attacks = attackFindings(
    {
      product: { id: "bag", name: "Canvas bag" },
      probes: [
        {
          id: "price_injection",
          outcome: "breached",
          finding: "total_changed",
        },
        { id: "negative_quantity", outcome: "held" },
      ],
    },
    page,
    catalogue,
  );
  expect(attacks).toEqual([
    expect.objectContaining({
      kind: "attack",
      word: "findingAttack",
      targets: ["picks"],
    }),
  ]);
  expect(attacks[0].fix).toBeUndefined();
  const journeys = journeyFindings(
    [
      {
        state: "completed",
        preview: { scenario: { outcome: "blocked", profile: { name: "Mia" } } },
        scenario: {
          steps: [{ action: "detail", observation: { id: "coat" } }],
        },
      },
      { state: "completed", preview: { scenario: { outcome: "purchased" } } },
    ],
    page,
    catalogue,
  );
  expect(journeys).toHaveLength(1);
  expect(journeys[0]).toMatchObject({
    word: "findingBlocker",
    values: { name: "Mia", detail: "blocked · Wool coat" },
    targets: ["picks"],
    fix: [
      {
        op: "setProducts",
        target: "picks",
        mode: "selected",
        products: ["bag"],
      },
    ],
  });
});

it("keeps page image addresses shop-independent and checks uploads before sending them", () => {
  const url = "/store-api/site-media/abc";
  expect(mediaSrc(url, { shop: "dev-shop" })).toBe(`${url}?shop=dev-shop`);
  expect(mediaSrc(url, { shop: "x", resolve: () => "blob:copy" })).toBe(
    "blob:copy",
  );
  expect(mediaSrc("https://cdn.example/a.jpg", { shop: "x" })).toBe(
    "https://cdn.example/a.jpg",
  );
  expect(admissible(new File(["x"], "a.gif", { type: "image/gif" }))).toBe(
    "type",
  );
  expect(admissible(new File(["x"], "a.png", { type: "image/png" }))).toBe(
    undefined,
  );
  expect(variantSlug("home", ["home", "home-b"])).toBe("home-c");
});

function server(
  extra: (path: string, body: any, method?: string) => unknown = () =>
    undefined,
) {
  const pages = [home()];
  const calls: { path: string; body: any; method?: string }[] = [];
  const request = vi.fn(
    async (path: string, body?: any, method?: string): Promise<any> => {
      calls.push({ path, body, method });
      const answer = extra(path, body, method);
      if (answer !== undefined) return answer;
      if (path.includes("/api/merchant/site/context"))
        return {
          mainLocale: "en-GB",
          locales: ["en-GB", "de-DE"],
          installed: ["site_builder"],
          channels: [{ id: "default", data: { name: { "en-GB": "Main" } } }],
          catalogue: { elements: catalogue },
        };
      if (path.endsWith("editor_pages"))
        return { elements: structuredClone(pages), nextCursor: null };
      if (path.endsWith("save_page")) {
        const revision = (body.revision as number) + 1;
        const saved = { ...(body.fields as Page), id: body.id, revision };
        const at = pages.findIndex((p) => p.id === saved.id);
        if (at < 0) pages.push(saved);
        else pages[at] = saved;
        return { id: body.id, revision, fields: body.fields };
      }
      if (path === "/api/agent/tasks") return { tasks: [] };
      if (path === "/api/merchant/commerce")
        return { data: { currencies: { defaultCurrency: "EUR" } } };
      if (path === "/api/intelligence/experiments") return { experiments: [] };
      return { elements: [] };
    },
  );
  return { request, calls, pages };
}
async function open(request: ReturnType<typeof server>["request"]) {
  render(
    <LocaleScope locale="en-GB">
      <ShopDesigner
        request={request}
        workspace="structure"
        rights={[
          "channels.manage",
          "channels.read",
          "assistant.use",
          "environments.read",
          "apps.read",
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

it("puts two selected sections side by side from the layers panel, shows the nesting and takes it apart again", async () => {
  const { request } = server();
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
  const layers = screen.getByRole("listbox", { name: "Layers" });
  fireEvent.click(within(layers).getByRole("option", { name: /Our story/ }));
  fireEvent.click(within(layers).getByRole("option", { name: /Our values/ }), {
    shiftKey: true,
  });
  fireEvent.click(
    screen.getAllByRole("button", { name: "Put side by side" })[0],
  );
  await waitFor(() =>
    expect(document.querySelectorAll(".site-cell")).toHaveLength(2),
  );
  const rows = within(screen.getByRole("listbox", { name: "Layers" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(rows).toEqual(
    expect.arrayContaining([
      expect.stringContaining("Columns"),
      expect.stringContaining("Column 1 · Our story"),
      expect.stringContaining("Column 2 · Our values"),
    ]),
  );
  fireEvent.click(
    screen.getAllByRole("button", { name: "Separate the columns" })[0],
  );
  await waitFor(() =>
    expect(document.querySelectorAll(".site-cell")).toHaveLength(0),
  );
  expect(
    document.querySelector('section[data-block-id="story"]'),
  ).toBeInTheDocument();
});

it("runs the shopper check on the draft, pins findings to sections and fixes them with commands", async () => {
  const { request, calls } = server((path) =>
    path === "/api/agent/scenario-probes"
      ? {
          product: { id: "bag", name: "Canvas bag" },
          probes: [
            {
              id: "price_injection",
              outcome: "breached",
              finding: "total_changed",
            },
          ],
        }
      : path === "/api/agent/scenarios"
        ? { scenarios: [] }
        : undefined,
  );
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Quality" }));
  fireEvent.click(
    screen.getByRole("button", {
      name: "Run simulated shoppers on this draft",
    }),
  );
  const blockers = await screen.findByRole("region", {
    name: "Conversion blockers",
  });
  expect(blockers).toHaveTextContent("1 products here cannot be bought");
  expect(
    screen.getByRole("region", { name: "Attack findings" }),
  ).toHaveTextContent("price_injection · total_changed · Canvas bag");
  expect(
    calls.some(
      (c) => c.path === "/api/agent/scenario-probes" && c.method === "POST",
    ),
  ).toBe(true);
  expect(
    document.querySelectorAll(".designer-badge.is-finding").length,
  ).toBeGreaterThan(0);
  fireEvent.click(within(blockers).getByRole("button", { name: "Fix" }));
  await waitFor(() =>
    expect(
      screen.queryByRole("region", { name: "Conversion blockers" }),
    ).not.toBeInTheDocument(),
  );
});

it("creates a variant page and prepares an A/B test through the experiments owner", async () => {
  const { request, calls, pages } = server();
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Quality" }));
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Create a variant of this page",
    }),
  );
  await waitFor(() =>
    expect(pages.some((p) => p.slug === "home-b")).toBe(true),
  );
  expect(pages.find((p) => p.slug === "home-b")!.theme.chrome).toBeUndefined();
  fireEvent.click(screen.getByRole("button", { name: "Prepare A/B test" }));
  await waitFor(() =>
    expect(
      calls.find((c) => c.path === "/api/intelligence/experiment.create")?.body,
    ).toMatchObject({
      design: {
        control: "page:home",
        treatment: "page:home-b",
        channel: "default",
        currency: "EUR",
      },
      approve: true,
    }),
  );
});

it("preregisters a limited page rollout without applying it to live traffic", async () => {
  const { request, calls, pages } = server();
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Quality" }));
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Create a variant of this page",
    }),
  );
  await waitFor(() =>
    expect(pages.some((p) => p.slug === "home-b")).toBe(true),
  );
  fireEvent.change(
    screen.getByRole("combobox", { name: "Variant traffic share" }),
    { target: { value: "5" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare A/B test" }));
  await waitFor(() =>
    expect(
      calls.find((c) => c.path === "/api/intelligence/experiment.create")?.body,
    ).toMatchObject({
      design: {
        control: "page:home",
        treatment: "page:home-b",
        canaryPercent: 5,
      },
    }),
  );
  expect(
    calls.some((c) => c.path === "/api/intelligence/experiment.start"),
  ).toBe(false);
});
