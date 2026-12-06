/** Feed editor: a new feed is created from every setting (target, rules, mapping, shipping, seller policies, defaults, cadence); a saved feed publishes, rotates its address, copies it and is deleted only after confirmation. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import FeedEditor from "../../../components/catalog/ui/admin/catalog/FeedEditor";
import {
  draftFeed,
  type FeedSummary,
} from "../../../components/catalog/ui/admin/catalog/feeds-model";

const shop = {
  channels: [
    { id: "web", name: { "en-GB": "Web shop" } },
    { id: "agents", name: "Agent channel" },
  ],
  currencies: ["EUR", "CHF"],
  locales: ["en-GB", "de-DE"],
  surfaces: ["google_merchant", "openai_feed", "custom_surface"],
};
const category = (
  id: string,
  translations: Record<string, { name?: string }>,
) =>
  ({
    id,
    parentId: null,
    position: 0,
    revision: 1,
    data: { active: true, visible: true, translations },
  }) as any;
const categories = [
  category("lamps", { "en-GB": { name: "Lamps" } }),
  category("chairs", { de: { name: "Stühle" } }),
  category("rugs", { fr: {}, es: { name: "Alfombras" } }),
  category("bare", {}),
];
const counts = {
  valid: 1,
  invalid: 0,
  deleted: 0,
  mapped: 1,
  surfaceErrors: 0,
  pendingSuggestions: 0,
};

afterEach(() => vi.restoreAllMocks());

function view(summary: FeedSummary, request: any, canWrite = true) {
  const onSaved = vi.fn(),
    onDeleted = vi.fn();
  render(
    <LocaleScope locale="en-GB">
      <FeedEditor
        request={request}
        summary={summary}
        shop={shop}
        categories={categories}
        canWrite={canWrite}
        onSaved={onSaved}
        onDeleted={onDeleted}
      />
    </LocaleScope>,
  );
  return { onSaved, onDeleted };
}

it("creates a feed with every setting", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (_path: string, body: any, _method?: string) => ({
    feed: { ...body, id: "new-feed", revision: 1, status: "building" },
  }));
  const { onSaved } = view(
    { feed: draftFeed(shop), fileUrl: "", counts },
    request,
  );
  expect(screen.getAllByRole("option", { name: "Alfombras" })).toHaveLength(2);
  expect(screen.getAllByRole("option", { name: "Stühle" })).toHaveLength(2);
  expect(screen.getAllByRole("option", { name: "bare" })).toHaveLength(2);

  await user.type(screen.getByLabelText("Name"), "Google DE");
  await user.selectOptions(screen.getByLabelText("Surface"), "custom_surface");
  await user.selectOptions(screen.getByLabelText("Sales channel"), "agents");
  await user.type(screen.getByLabelText(/Target country/), "de");
  await user.selectOptions(screen.getByLabelText("Currency"), "CHF");
  await user.selectOptions(screen.getByLabelText("Feed language"), "de-DE");
  const url = screen.getByLabelText("Storefront address (https)");
  await user.clear(url);
  await user.type(url, "https://shop.example.test//");
  await user.click(screen.getByRole("switch", { name: "Feed active" }));
  await user.selectOptions(
    screen.getByLabelText("Only these categories (none selected: all)"),
    ["lamps", "chairs"],
  );
  await user.selectOptions(
    screen.getByLabelText("Leave out these categories"),
    ["rugs"],
  );
  await user.click(
    screen.getByRole("checkbox", { name: "Only products in stock" }),
  );
  await user.selectOptions(screen.getByLabelText("Condition"), "used");
  await user.type(
    screen.getByLabelText(/Brand for products without one/),
    " Lumen ",
  );
  await user.type(screen.getByLabelText(/Google product category/), "  ");
  await user.click(screen.getByRole("button", { name: "+ Add rate" }));
  await user.click(screen.getByRole("button", { name: "+ Add rate" }));
  await user.type(screen.getAllByLabelText("Service")[0], "Standard");
  await user.type(screen.getAllByLabelText("Price")[0], "4.90");
  await user.click(screen.getAllByRole("button", { name: "Remove" })[1]);
  await user.type(screen.getByLabelText("Seller name"), "Lumen GmbH");
  await user.type(
    screen.getByLabelText("Privacy policy (https)"),
    "https://shop.example.test/privacy",
  );
  await user.type(
    screen.getByLabelText("Terms of service (https)"),
    "https://shop.example.test/terms",
  );
  await user.click(screen.getByRole("switch", { name: "Listed in search" }));
  await user.click(
    screen.getByRole("switch", { name: "Purchasable in the agent checkout" }),
  );
  await user.click(
    screen.getByRole("switch", {
      name: "Push changes to the surface (connected app)",
    }),
  );
  const delta = screen.getByLabelText("Minutes between change publications");
  await user.clear(delta);
  await user.type(delta, "30");
  const full = screen.getByLabelText("Hours between full publications");
  await user.clear(full);
  await user.type(full, "48");
  await user.click(screen.getByRole("button", { name: "Save feed" }));

  await waitFor(() => expect(onSaved).toHaveBeenCalledWith("new-feed"));
  const [path, body, method] = request.mock.calls[0];
  expect([path, method]).toEqual(["/api/merchant/feeds", "POST"]);
  expect(body).toMatchObject({
    revision: null,
    channelId: "agents",
    surface: "custom_surface",
    name: "Google DE",
    enabled: true,
    config: {
      country: "DE",
      currency: "CHF",
      language: "de-DE",
      shopUrl: "https://shop.example.test",
      rules: {
        categories: ["lamps", "chairs"],
        excludeCategories: ["rugs"],
        onlyAvailable: true,
      },
      mapping: {
        condition: "used",
        defaultBrand: "Lumen",
        defaultGoogleCategory: null,
      },
      shipping: [{ service: "Standard", price: "4.90" }],
      seller: {
        name: "Lumen GmbH",
        privacyPolicy: "https://shop.example.test/privacy",
        termsOfService: "https://shop.example.test/terms",
        returnPolicy: null,
      },
      schedule: { deltaMinutes: 30, fullHours: 48, push: true },
      enableSearch: false,
      enableCheckout: true,
    },
  });
});

it("publishes, rotates, copies and deletes a saved feed", async () => {
  const user = userEvent.setup();
  const feed = {
    ...draftFeed(shop),
    id: "google",
    name: "Google",
    surface: "openai_feed",
    revision: 7,
    lastError: "Surface rejected 2 items",
  };
  feed.config = {
    ...feed.config,
    country: "DE",
    shopUrl: "https://shop.example.test",
  };
  const request = vi.fn(async (path: string, body?: any, method?: string) => {
    if (method === "PUT") return { feed: { ...feed, ...body, revision: 8 } };
    if (path.endsWith("/rotate")) return {};
    if (body?.full) throw new Error("full run already queued");
    return {};
  });
  const writeText = vi.fn(async () => undefined);
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText },
    configurable: true,
  });
  const { onSaved, onDeleted } = view(
    {
      feed,
      fileUrl: "https://shop.example.test/feeds/google.xml?sig=1",
      counts,
    },
    request,
  );
  expect(screen.getByText("Surface rejected 2 items")).toBeTruthy();
  expect(
    screen.queryByRole("switch", {
      name: "Push changes to the surface (connected app)",
    }),
  ).toBeNull();

  await user.click(screen.getByRole("button", { name: "Publish changes now" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith("/api/merchant/feeds/google/sync", {
      full: false,
    }),
  );
  await user.click(screen.getByRole("button", { name: "Publish everything" }));
  expect(await screen.findByText("full run already queued")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Copy" }));
  expect(writeText).toHaveBeenCalledWith(
    "https://shop.example.test/feeds/google.xml?sig=1",
  );
  expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "New address" }));
  await waitFor(() => expect(onSaved).toHaveBeenCalledWith("google"));

  const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(false);
  await user.click(screen.getByRole("button", { name: "Delete feed" }));
  expect(confirm).toHaveBeenCalled();
  expect(onDeleted).not.toHaveBeenCalled();
  confirm.mockReturnValueOnce(true);
  await user.click(screen.getByRole("button", { name: "Delete feed" }));
  await waitFor(() => expect(onDeleted).toHaveBeenCalled());
  expect(request).toHaveBeenCalledWith(
    "/api/merchant/feeds/google?revision=7",
    undefined,
    "DELETE",
  );

  await user.type(screen.getByLabelText("Name"), " v2");
  await user.click(screen.getByRole("button", { name: "Save feed" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/feeds/google",
      expect.objectContaining({ revision: 7, name: "Google v2" }),
      "PUT",
    ),
  );
});
