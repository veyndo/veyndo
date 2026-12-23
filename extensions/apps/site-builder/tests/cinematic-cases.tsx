/** Cinematic experiences: element contracts, templates filled from real shop data, scroll-scene math, cinematic quality checks, storefront rendering, the palette's one-click templates and the timeline panel. */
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
import { cinematicElements, parseCinematic } from "../cinematic/elements";
import {
  experienceTemplates,
  templateBlocks,
  elementDefaults,
  type Shop,
} from "../cinematic/templates";
import { isPlaceholder } from "../cinematic/template-copy";
import {
  frameAt,
  observeScenes,
  passOf,
  sceneProgress,
} from "../cinematic/scenes";
import { cinematicIssues, type Issue } from "../studio/QualityPanel";
import { useSectionName } from "../studio/section-name";
import CinematicElement, { remaining } from "../cinematic/CinematicElement";
import { cinematicProducts } from "../site-parts";
import { presetOf, scenePresets } from "../studio/TimelinePanel";
import CinematicForm from "../cinematic/CinematicForm";
import { hasCinematicWord } from "../cinematic/cinematic-i18n";
import { z } from "zod";

localStorage.setItem("veyndo.designer.coach.v1", "done");
const media = (id: string) => [
  { id, url: `/media/demo/fashion/${id}.webp`, view: "front" },
];
const catalogue: SiteProduct[] = [
  { id: "bag", name: "Canvas bag", price: 40, stock: 3, media: media("bag") },
  { id: "coat", name: "Wool coat", price: 190, stock: 5, media: media("coat") },
  {
    id: "blazer",
    name: "Blazer",
    price: 150,
    stock: 0,
    media: media("blazer"),
  },
];
const shop = (over: Partial<Shop> = {}): Shop => ({
  products: catalogue,
  locales: ["en-GB", "de-DE"],
  mainLocale: "en-GB",
  channel: "default",
  now: Date.parse("2026-11-28T12:00:00Z"),
  ...over,
});

it("fills all six templates from the shop's real products and languages, with valid elements and no invented quotes", () => {
  expect(experienceTemplates).toHaveLength(6);
  for (const template of experienceTemplates) {
    const blocks = templateBlocks(template, shop());
    expect(blocks.length).toBeGreaterThanOrEqual(4);
    for (const b of blocks) {
      expect(b.kind).toBe("part");
      expect(parseCinematic(b.part!.id, b.part!.config).ok).toBe(true);
      for (const id of cinematicProducts(b.part!.config))
        expect(catalogue.map((p) => p.id)).toContain(id);
      const config = b.part!.config as Record<string, any>;
      if (b.part!.id === "cinema-quote")
        expect(isPlaceholder(config.quote["en-GB"])).toBe(true);
      if (config.headline)
        expect(Object.keys(config.headline)).toEqual(
          expect.arrayContaining(["en-GB", "de-DE"]),
        );
    }
  }
  // A shop whose main language has no bundled copy still gets text in its main language.
  const italian = elementDefaults(
    "cinema-hero",
    shop({ locales: ["it-IT"], mainLocale: "it-IT" }),
  )!;
  expect(Object.keys(italian.headline as object)).toEqual(["it-IT"]);
  // Elements that need media are left out instead of using invented images.
  expect(elementDefaults("cinema-lookbook", shop({ products: [] }))).toBeNull();
  // Sold-out products come last.
  expect(
    (elementDefaults("cinema-spotlight", shop()) as { productId: string })
      .productId,
  ).toBe("bag");
});

it("edits every element from its schema with a word for every field and choice", () => {
  const names = new Set<string>();
  const walk = (schema: Record<string, any>, name = "") => {
    if (name) names.add(name);
    for (const [k, v] of Object.entries(schema.properties ?? {}))
      walk(v as Record<string, any>, k);
    if (schema.items) walk(schema.items);
    for (const value of schema.enum ?? [])
      expect(hasCinematicWord(`v.${value}`), `v.${value}`).toBe(true);
  };
  for (const e of cinematicElements) {
    walk(z.toJSONSchema(e.config, { io: "input" }) as Record<string, any>);
    const config = (elementDefaults(e.id, shop()) ?? {}) as Record<
      string,
      unknown
    >;
    const onChange = vi.fn();
    const { unmount } = render(
      <LocaleScope locale="en-GB">
        <CinematicForm
          id={e.id}
          config={config}
          products={catalogue}
          pages={[]}
          disabled={false}
          onChange={onChange}
        />
      </LocaleScope>,
    );
    expect(
      screen.getByRole("region", { name: "Element settings" }),
    ).toBeInTheDocument();
    unmount();
  }
  for (const name of names)
    expect(hasCinematicWord(`f.${name}`), `f.${name}`).toBe(true);
  expect(hasCinematicWord("v.category")).toBe(true);
});

it("keeps every element configuration bounded and typed", () => {
  expect(cinematicElements).toHaveLength(13);
  expect(
    parseCinematic("cinema-hero", { headline: { "en-GB": "x" }, overlay: 95 })
      .ok,
  ).toBe(false);
  expect(
    parseCinematic("cinema-stage", {
      items: [{ kind: "script", x: 1, y: 1, w: 1, h: 1 }],
    }).ok,
  ).toBe(false);
  expect(
    parseCinematic("cinema-countdown", {
      headline: {},
      endsAt: "2026-12-01T00:00:00Z",
    }).ok,
  ).toBe(true);
  expect(parseCinematic("cinema-unknown", {}).ok).toBe(false);
});

it("computes scroll progress, eased keyframes and the subtle intensity", () => {
  expect(passOf({ top: 800, height: 400 }, 800)).toBe(0);
  expect(passOf({ top: -400, height: 400 }, 800)).toBe(1);
  expect(sceneProgress(0.1, 20, 60)).toBe(0);
  expect(sceneProgress(0.6, 20, 60)).toBe(1);
  expect(sceneProgress(0.4, 20, 60)).toBeCloseTo(0.5, 5);
  const scene = {
    start: 0,
    end: 100,
    from: { opacity: 0, y: 100, scale: 120 },
    to: {},
  };
  expect(frameAt(scene, 0)).toMatchObject({
    opacity: "0",
    transform: "translate(0px, 100px) scale(1.2) rotate(0deg)",
  });
  expect(frameAt(scene, 1)).toMatchObject({
    opacity: "1",
    transform: "translate(0px, 0px) scale(1) rotate(0deg)",
  });
  expect(frameAt(scene, 0, 0.5).transform).toBe(
    "translate(0px, 50px) scale(1.1) rotate(0deg)",
  );
  expect(presetOf(scenePresets.fadeUp)).toBe("fadeUp");
  expect(presetOf({ start: 1, end: 2, from: {}, to: {} })).toBe("custom");
  // The server returns objects with sorted keys; the preset is still recognised.
  expect(
    presetOf({ end: 40, from: { y: 80, opacity: 0 }, start: 0, to: {} }),
  ).toBe("fadeUp");
});

it("draws every section of a frame that never scrolls as it looks in the middle of the screen", () => {
  const page = document.createElement("div");
  page.dataset.motion = "expressive";
  const section = document.createElement("section");
  section.dataset.cine = "";
  section.setAttribute("data-cine-scroll", JSON.stringify(scenePresets.fadeUp));
  page.append(section);
  document.body.append(page);
  // The section stands far below the first screen.
  section.getBoundingClientRect = () => ({ top: 9000, height: 400 }) as DOMRect;
  let stop = observeScenes(page);
  expect(section.style.opacity).toBe("0");
  stop();
  page.style.setProperty("--site-vh", "8px");
  stop = observeScenes(page);
  expect(section.style.opacity).toBe("1");
  expect(section.style.getPropertyValue("--cine-pass")).toBe("0.5000");
  stop();
  page.remove();
});

it("names a section in the quality checks by its headline or its kind, never by its ID", () => {
  const page: Page = {
    ...newPage("default", "en-GB", "Launch"),
    id: "p",
    revision: 1,
  };
  const large = { start: 0, end: 40, from: { x: -400 }, to: {} };
  page.content.blocks = [
    {
      ...newBlock("part", "en-GB", ""),
      id: "season_3",
      style: { base: { scroll: large } },
      part: {
        id: "cinema-marquee",
        version: 1,
        config: { items: [{ text: { "en-GB": "New" } }] },
      },
    },
    {
      ...newBlock("text", "en-GB", "Made slowly"),
      id: "text_9",
      style: { base: { scroll: large } },
    },
  ];
  let issues: Issue[] = [];
  function Checks() {
    issues = cinematicIssues(page, {}, "en-GB", "en-GB", useSectionName());
    return null;
  }
  render(
    <LocaleScope locale="en-GB">
      <Checks />
    </LocaleScope>,
  );
  expect(
    issues
      .filter((i) => i.word === "cineMovementLarge")
      .map((i) => i.values!.section),
  ).toEqual(["Marquee", "Made slowly"]);
});

it("checks motion, accessibility and performance of cinematic sections with command fixes", () => {
  const page: Page = {
    ...newPage("default", "en-GB", "Launch"),
    id: "p",
    revision: 1,
  };
  page.content.blocks = [
    ...templateBlocks("brand", shop()),
    {
      ...newBlock("part", "en-GB", ""),
      id: "fast",
      part: {
        id: "cinema-slider",
        version: 1,
        config: {
          slides: [{ image: "/media/demo/fashion/bag.webp" }],
          autoplay: true,
          interval: 3,
        },
      },
    },
    {
      ...newBlock("part", "en-GB", ""),
      id: "over",
      part: {
        id: "cinema-countdown",
        version: 1,
        config: {
          headline: { "en-GB": "Sale" },
          endsAt: "2026-11-01T00:00:00Z",
        },
      },
    },
  ];
  const issues = cinematicIssues(
    page,
    {},
    "en-GB",
    "en-GB",
    (block) => block.kind,
    Date.parse("2026-11-28T12:00:00Z"),
  );
  const words = issues.map((i) => i.word);
  expect(words).toEqual(
    expect.arrayContaining([
      "cineMotionOff",
      "cineQuotePlaceholder",
      "cineAutoplayFast",
      "cineCountdownEnded",
    ]),
  );
  expect(issues.find((i) => i.word === "cineMotionOff")!.fix).toEqual([
    { op: "setTheme", token: "motion", value: "subtle" },
  ]);
  expect(
    issues.find((i) => i.word === "cineAutoplayFast")!.fix![0],
  ).toMatchObject({ op: "setPart", target: "fast" });
  page.theme = { motion: "expressive" };
  expect(
    cinematicIssues(page, {}, "en-GB", "en-GB", (block) => block.kind).map(
      (i) => i.word,
    ),
  ).not.toContain("cineMotionOff");
});

it("renders cinematic elements with real products only, accessible controls and an ended countdown", () => {
  const onAdd = vi.fn();
  render(
    <LocaleScope locale="en-GB">
      <CinematicElement
        id="cinema-lookbook"
        config={{
          image: "/media/demo/fashion/bag.webp",
          headline: { "en-GB": "The look" },
          hotspots: [
            { productId: "coat", x: 40, y: 50 },
            { productId: "gone", x: 60, y: 50 },
          ],
        }}
        products={catalogue}
        language="en-GB"
        mainLocale="en-GB"
        preview={false}
        channel="default"
        onAdd={onAdd}
      />
      <CinematicElement
        id="cinema-countdown"
        config={{
          headline: { "en-GB": "Sale" },
          endsAt: "2020-01-01T00:00:00Z",
        }}
        products={catalogue}
        language="en-GB"
        mainLocale="en-GB"
        preview={false}
        channel="default"
      />
      <CinematicElement
        id="cinema-slider"
        config={{
          slides: [
            {
              image: "/media/demo/fashion/bag.webp",
              headline: { "en-GB": "One" },
            },
            {
              image: "/media/demo/fashion/coat.webp",
              headline: { "en-GB": "Two" },
            },
          ],
        }}
        products={catalogue}
        language="en-GB"
        mainLocale="en-GB"
        preview={false}
        channel="default"
      />
    </LocaleScope>,
  );
  const spots = screen.getAllByRole("button", { name: /^Show / });
  expect(spots).toHaveLength(1);
  fireEvent.click(spots[0]);
  fireEvent.click(
    within(screen.getByRole("dialog", { name: "Wool coat" })).getByRole(
      "button",
      { name: "Add to cart" },
    ),
  );
  expect(onAdd).toHaveBeenCalledWith("coat", 1);
  expect(screen.getByText("This offer has ended")).toBeInTheDocument();
  expect(
    screen.getByRole("group", { name: "Slide 1 of 2" }),
  ).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  expect(
    remaining("2026-11-29T12:00:00Z", Date.parse("2026-11-28T12:00:00Z")),
  ).toEqual({ days: 1, hours: 0, minutes: 0, seconds: 0 });
});

function server() {
  const home = {
    ...newPage("default", "en-GB", "Home"),
    id: "page_home",
    slug: "home",
    revision: 3,
  };
  home.content.blocks = [
    { ...newBlock("hero", "en-GB", "Spring"), id: "hero" },
  ];
  const pages = [home];
  const request = vi.fn(async (path: string, body?: any): Promise<any> => {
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
      const saved = {
        ...(body.fields as Page),
        id: body.id,
        revision: body.revision + 1,
      };
      const at = pages.findIndex((p) => p.id === saved.id);
      if (at < 0) pages.push(saved);
      else pages[at] = saved;
      return { id: body.id, revision: saved.revision, fields: body.fields };
    }
    if (path === "/api/agent/tasks") return { tasks: [] };
    return { elements: [] };
  });
  return { request, pages };
}
async function open(request: ReturnType<typeof server>["request"]) {
  render(
    <LocaleScope locale="en-GB">
      <ShopDesigner
        request={request}
        workspace="cine"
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

it("creates a complete cinematic page from a template in one click and inserts single elements from the palette", async () => {
  const { request, pages } = server();
  await open(request);
  fireEvent.click(screen.getByRole("tab", { name: "Elements" }));
  fireEvent.click(screen.getByRole("button", { name: /Marquee/ }));
  await waitFor(() =>
    expect(document.querySelector(".cine-marquee")).toBeInTheDocument(),
  );
  fireEvent.click(screen.getByRole("tab", { name: "Elements" }));
  fireEvent.click(
    await screen.findByRole("button", { name: /Product launch/ }),
  );
  await waitFor(() =>
    expect(pages.some((p) => p.slug.startsWith("launch-"))).toBe(true),
  );
  const launch = pages.find((p) => p.slug.startsWith("launch-"))!;
  expect(launch.status).toBe("draft");
  expect(launch.content.blocks.map((b) => b.part?.id)).toEqual([
    "cinema-hero",
    "cinema-text-reveal",
    "cinema-scroll-story",
    "cinema-spotlight",
    "cinema-countdown",
  ]);
  expect(launch.theme.motion).toBe("expressive");
  await waitFor(() =>
    expect(document.querySelector(".cine-hero")).toBeInTheDocument(),
  );
});

it("animates a section on a scroll timeline per viewport with presets, keyframes and preview scrubbing", async () => {
  const { request } = server();
  await open(request);
  fireEvent.click(
    document.querySelector<HTMLElement>('section[data-block-id="hero"]')!,
  );
  // The same panel opens from the section toolbar and sits in the inspector beside the element editor.
  fireEvent.click(screen.getByRole("button", { name: "Scene and timeline" }));
  expect(
    screen.getAllByRole("group", { name: "Scene and timeline" }),
  ).toHaveLength(2);
  const panel = screen.getAllByRole("group", { name: "Scene and timeline" })[0];
  fireEvent.change(
    within(panel).getByRole("combobox", { name: "Scroll animation" }),
    { target: { value: "zoomOut" } },
  );
  await waitFor(() =>
    expect(
      document
        .querySelector('[data-block-id="hero"]')!
        .getAttribute("data-cine-scroll-b"),
    ).toContain('"scale":115'),
  );
  fireEvent.change(
    within(panel).getByRole("slider", { name: "Preview at 100%" }),
    {
      target: { value: "30" },
    },
  );
  expect(document.querySelector('[data-cine-scrub="30"]')).toBeInTheDocument();
  fireEvent.change(
    within(panel).getByRole("combobox", { name: "Shop motion" }),
    { target: { value: "subtle" } },
  );
  await waitFor(() =>
    expect(
      within(panel).getByRole("combobox", { name: "Shop motion" }),
    ).toHaveValue("subtle"),
  );
});
