/** Catalog regressions exercise actual list/detail components and the safe public description renderer. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ProductDataView from "../../../components/catalog/ui/admin/catalog/ProductDataView";
import ProductEditor from "../../../components/catalog/ui/admin/catalog/ProductEditor";
import RichDescription from "../../src/shared/content/RichDescription";
import { editorDocument } from "../../src/shared/content/editor/rich-conversion";
import { newDraft } from "../../../components/catalog/ui/admin/catalog/catalog-model";
import CategoriesWorkspace, {
  orderedCategories,
} from "../../../components/catalog/ui/admin/catalog/CategoriesWorkspace";
vi.mock("../../src/shared/apps/AppSurfaces", async (original) => ({
  ...(await original<typeof import("../../src/shared/apps/AppSurfaces")>()),
  AppSurfaceSlot: () => null,
}));
const row = {
  id: "p1",
  name: "Oak chair",
  category: "furniture",
  active: true,
  price: 39.9,
  stock: 3,
  productNumber: "OAK-1",
  variantCount: 2,
  media: [],
};
it("searches and filters through the server instead of hiding the current page", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string) =>
    path === "/api/merchant/categories"
      ? { elements: [] }
      : { elements: path.includes("absent") ? [] : [row], nextCursor: null },
  );
  render(
    <LocaleProvider>
      <ProductDataView request={request} />
    </LocaleProvider>,
  );
  expect(
    await screen.findByRole("button", { name: /Oak chair/ }),
  ).toBeVisible();
  await user.type(screen.getByRole("searchbox"), "absent");
  expect(await screen.findByText("No matching results")).toBeVisible();
  expect(request).toHaveBeenCalledWith(
    expect.stringContaining("search=absent"),
  );
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  await user.selectOptions(screen.getByLabelText("Status"), "false");
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      expect.stringContaining("active=false"),
    ),
  );
});
it("creates a revision-zero aggregate without fabricating translations", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async () => ({ id: "created", revision: 1 }));
  const created = vi.fn();
  render(
    <LocaleProvider>
      <ProductEditor
        id=""
        request={request}
        categories={[]}
        onBack={vi.fn()}
        onCreated={created}
      />
    </LocaleProvider>,
  );
  await user.type(screen.getByLabelText("Name"), "New object");
  await user.type(screen.getByLabelText("Product number"), "NEW-1");
  await user.click(screen.getByRole("tab", { name: "Prices & stock" }));
  await user.clear(screen.getByLabelText("Price"));
  await user.type(screen.getByLabelText("Price"), "29.95");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() => expect(created).toHaveBeenCalledWith("created"));
  const [path, payload, method] = request.mock.calls.find(
    (args: any) => args[2] === "POST",
  ) as any;
  expect(path).toBe("/api/merchant/products");
  expect(method).toBe("POST");
  expect(payload.revision).toBe(0);
  expect(payload.commerce.price).toBe(29.95);
  expect(payload.translations.de.name).toBeNull();
  expect(payload.catalog.active).toBe(false);
  expect(payload).not.toHaveProperty("id");
});
it("asks for the main-language name instead of sending an empty one", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async () => ({ id: "created", revision: 1 }));
  render(
    <LocaleProvider>
      <ProductEditor
        id=""
        request={request}
        categories={[]}
        onBack={vi.fn()}
        onCreated={vi.fn()}
      />
    </LocaleProvider>,
  );
  const language = screen.getByLabelText("Content language");
  await user.selectOptions(language, "de");
  await user.type(screen.getByLabelText("Name"), "Leinenhemd");
  await user.type(screen.getByLabelText("Product number"), "LIN-1");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Enter the product name in the shop's main language.",
  );
  expect(language).toHaveValue("en");
  expect(request.mock.calls.some((args: any) => args[2] === "POST")).toBe(
    false,
  );
});
it("retains dirty edits after a conflict and requires an explicit discard when leaving", async () => {
  const user = userEvent.setup();
  const d = newDraft();
  d.id = "p1";
  d.revision = 4;
  d.catalog.productNumber = "OAK-1";
  Object.values(d.translations).forEach((t) => (t.name = "Oak chair"));
  const back = vi.fn();
  const request = vi.fn(async (_p: string, _b?: unknown, method?: string) => {
    if (method === "PUT") throw new Error("Product changed");
    return d;
  });
  render(
    <LocaleProvider>
      <ProductEditor
        id="p1"
        request={request}
        categories={[]}
        onBack={back}
        onCreated={vi.fn()}
      />
    </LocaleProvider>,
  );
  await screen.findByDisplayValue("Oak chair");
  await user.type(screen.getByLabelText("Name"), " edited");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Product changed");
  expect(screen.getByLabelText("Name")).toHaveValue("Oak chair edited");
  await user.click(screen.getByRole("button", { name: "Back to products" }));
  expect(back).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Discard changes" }));
  expect(back).toHaveBeenCalledOnce();
});
it("omits untouched stock and refreshes both clocks and quantities after a concurrent sale", async () => {
  const user = userEvent.setup();
  const draft = { ...newDraft(), id: "p1", revision: 4, contentRevision: 2 };
  draft.translations.en.name = "Oak chair";
  draft.catalog.productNumber = "OAK-1";
  draft.commerce.stock = 8;
  const request = vi.fn(async (_path: string, body?: any, method?: string) =>
    method === "PUT"
      ? {
          id: "p1",
          revision: 6,
          contentRevision: 3,
          stock: body.commerce.stock ?? 7,
        }
      : draft,
  );
  render(
    <LocaleProvider>
      <ProductEditor
        id="p1"
        request={request}
        categories={[]}
        onBack={vi.fn()}
        onCreated={vi.fn()}
      />
    </LocaleProvider>,
  );
  await screen.findByDisplayValue("Oak chair");
  await user.type(screen.getByLabelText("Name"), " edited");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Save product" })).toBeDisabled(),
  );
  const first = request.mock.calls.find((args) => args[2] === "PUT")![1];
  expect(first).toMatchObject({ revision: 4, contentRevision: 2 });
  expect(first.commerce).not.toHaveProperty("stock");
  await user.click(screen.getByRole("tab", { name: "Prices & stock" }));
  expect(screen.getByLabelText("Stock")).toHaveValue(7);
  await user.clear(screen.getByLabelText("Stock"));
  await user.type(screen.getByLabelText("Stock"), "9");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() =>
    expect(request.mock.calls.filter((args) => args[2] === "PUT")).toHaveLength(
      2,
    ),
  );
  expect(
    request.mock.calls.filter((args) => args[2] === "PUT")[1][1],
  ).toMatchObject({
    revision: 6,
    contentRevision: 3,
    commerce: { stock: 9 },
  });
});
it("preserves legacy emphasis and renders formatted editor documents without executing unknown nodes or URLs", () => {
  const doc = editorDocument([
    { type: "paragraph", text: "**Strong** and *soft*" },
    { type: "image", url: "https://example.test/image.jpg", text: "Caption" },
  ]);
  const { container } = render(
    <RichDescription
      blocks={[
        { type: "document", doc },
        { type: "document", doc: { type: "script", text: "bad" } },
        {
          type: "document",
          doc: { type: "image", attrs: { src: "javascript:alert(1)" } },
        },
      ]}
    />,
  );
  expect(container.querySelector("strong")).toHaveTextContent("Strong");
  expect(container.querySelector("em")).toHaveTextContent("soft");
  expect(container.querySelectorAll("img")).toHaveLength(1);
  expect(container.querySelector("script")).toBeNull();
});
it("keeps a dirty product draft when the translated transport changes and saves through the current transport", async () => {
  const user = userEvent.setup();
  const d = newDraft();
  d.id = "p1";
  d.revision = 4;
  Object.values(d.translations).forEach((t) => (t.name = "Oak chair"));
  d.catalog.productNumber = "OAK-1";
  const initial = vi.fn(async () => d);
  const translated = vi.fn(async () => ({ id: "p1", revision: 5 }));
  const view = (request: any) => (
    <LocaleProvider>
      <ProductEditor
        id="p1"
        request={request}
        categories={[]}
        onBack={vi.fn()}
        onCreated={vi.fn()}
      />
    </LocaleProvider>
  );
  const { rerender } = render(view(initial));
  await screen.findByDisplayValue("Oak chair");
  await user.type(screen.getByLabelText("Name"), " edited");
  rerender(view(translated));
  expect(screen.getByLabelText("Name")).toHaveValue("Oak chair edited");
  expect(translated).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() =>
    expect(translated).toHaveBeenCalledWith(
      "/api/merchant/products/p1",
      expect.objectContaining({
        revision: 4,
        translations: expect.objectContaining({
          en: expect.objectContaining({ name: "Oak chair edited" }),
        }),
      }),
      "PUT",
    ),
  );
});
it("orders category parents before children independent of server row order", () => {
  const categories = [
    { id: "b", parentId: "a", position: 0 },
    { id: "a", parentId: null, position: 1 },
    { id: "c", parentId: null, position: 0 },
  ] as any;
  expect(
    orderedCategories(categories).map((c) => [c.category.id, c.depth]),
  ).toEqual([
    ["c", 0],
    ["a", 0],
    ["b", 1],
  ]);
});
it("loads the category tree one level at a time and searches on the server, never the whole tree", async () => {
  const user = userEvent.setup();
  const node = (id: string, parentId: string | null, childCount: number) => ({
    id,
    parentId,
    position: 0,
    revision: 1,
    path: parentId ? ["root", id] : [id],
    childCount,
    data: {
      active: true,
      visible: true,
      type: "page",
      translations: { en: { name: "Name " + id } },
    },
  });
  const request = vi.fn(async (path: string) => {
    const query = new URLSearchParams(path.split("?")[1] ?? "");
    if (query.get("parentId") === "")
      return { elements: [node("root", null, 2)], nextCursor: null };
    if (query.get("parentId") === "root")
      return query.get("after")
        ? { elements: [node("lamps", "root", 0)], nextCursor: null }
        : { elements: [node("chairs", "root", 0)], nextCursor: "chairs" };
    if (query.get("search"))
      return { elements: [node("lamps", "root", 0)], nextCursor: null };
    if (query.get("ids")) return { elements: [node("root", null, 2)] };
    return { elements: [] };
  });
  render(
    <LocaleProvider>
      <CategoriesWorkspace request={request} onRefresh={() => {}} />
    </LocaleProvider>,
  );
  expect(
    await screen.findByRole("button", { name: /Name root/ }),
  ).toBeVisible();
  expect(screen.queryByRole("button", { name: /Name chairs/ })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Show subcategories" }));
  expect(
    await screen.findByRole("button", { name: /Name chairs/ }),
  ).toBeVisible();
  await user.click(
    screen.getByRole("button", { name: "Show more categories" }),
  );
  expect(
    await screen.findByRole("button", { name: /Name lamps/ }),
  ).toBeVisible();
  await user.type(
    screen.getByRole("searchbox", { name: "Search categories" }),
    "lam",
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/categories?search=lam&limit=50",
    ),
  );
  expect(
    request.mock.calls
      .map(([path]) => String(path))
      .filter((path) => path.startsWith("/api/merchant/categories"))
      .every((path) => path.includes("?")),
  ).toBe(true);
});
it("keeps read-only catalog navigation without offering creation or mutable product content", async () => {
  const user = userEvent.setup();
  const d = newDraft();
  d.id = "p1";
  d.catalog.productNumber = "OAK-1";
  d.translations.en.name = "Oak chair";
  d.extra.richDescription = {
    en: [{ type: "paragraph", text: "Readable **craftsmanship**" }],
  };
  d.commerce.media = [
    { id: "front", url: "/front.png", view: "Front" },
    { id: "back", url: "/back.png", view: "Back" },
  ];
  const category = {
    id: "cat",
    revision: 1,
    parentId: null,
    position: 0,
    data: {
      active: true,
      visible: true,
      type: "page",
      translations: { en: { name: "Furniture" }, de: { name: "Möbel" } },
    },
  };
  const request = vi.fn(async (path: string) =>
    path === "/api/merchant/products/p1"
      ? d
      : path.startsWith("/api/merchant/categories")
        ? { elements: [{ ...category, path: ["cat"], childCount: 0 }] }
        : {
            elements: path.includes("products?")
              ? [{ ...row, options: { color: "Blue" } }]
              : [],
          },
  );
  const { container } = render(
    <LocaleProvider>
      <ProductDataView request={request} canWrite={false} />
    </LocaleProvider>,
  );
  await user.click(await screen.findByRole("button", { name: /Oak chair/ }));
  expect(await screen.findByLabelText("Name")).toBeDisabled();
  expect(screen.getByRole("button", { name: "Save product" })).toBeDisabled();
  expect(
    screen.queryByRole("button", { name: /New product/ }),
  ).not.toBeInTheDocument();
  expect(container.querySelector("[contenteditable=true]")).toBeNull();
  expect(screen.getByText("craftsmanship")).toBeVisible();
  await user.click(screen.getByRole("tab", { name: "Prices & stock" }));
  expect(screen.getByLabelText("Price")).toBeDisabled();
  await user.click(screen.getByRole("tab", { name: "Media" }));
  expect(container.querySelector("input[type=file]")).toBeNull();
  await user.click(screen.getByRole("button", { name: /^Back$/ }));
  expect(screen.getByLabelText("Image URL")).toHaveValue("/back.png");
  expect(screen.getByLabelText("Image URL")).toBeDisabled();
  await user.click(screen.getByRole("tab", { name: "Variants" }));
  expect(
    await screen.findByRole("button", { name: /Colour: Blue/ }),
  ).toBeEnabled();
  expect(
    screen.queryByRole("button", { name: "Generate combinations" }),
  ).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Back to products" }));
  await user.click(screen.getByRole("tab", { name: "Categories" }));
  expect(
    screen.queryByRole("button", { name: /New category/ }),
  ).not.toBeInTheDocument();
  await user.click(await screen.findByRole("button", { name: /▱ Furniture/ }));
  await user.selectOptions(screen.getByLabelText("Content language"), "de-DE");
  expect(screen.getByLabelText("Name")).toHaveValue("Möbel");
  expect(screen.getByLabelText("Name")).toBeDisabled();
  // The label of the search says where the category stands now.
  expect(
    screen.getByLabelText("Parent category · Root", { exact: true }),
  ).toBeDisabled();
  expect(request.mock.calls.every((args: any[]) => args.length === 1)).toBe(
    true,
  );
});
