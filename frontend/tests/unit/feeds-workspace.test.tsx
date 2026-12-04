/** Feeds workspace: the list shows each feed's counts, a feed opens its settings, publishes changes on demand, approves a suggestion and lists its runs. */
import { QueryProvider } from "../../src/kit/query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import FeedsWorkspace from "../../../components/catalog/ui/admin/catalog/FeedsWorkspace";
import { draftFeed } from "../../../components/catalog/ui/admin/catalog/feeds-model";

const shop = {
  channels: [{ id: "web", name: { "en-GB": "Web shop" } }],
  currencies: ["EUR"],
  locales: ["en-GB"],
  surfaces: ["google_merchant"],
};
const feed = {
  ...draftFeed(shop),
  id: "google",
  name: "Google Shopping",
  enabled: true,
  revision: 3,
  status: "ready" as const,
  lastDeltaAt: "2026-12-01T10:00:00Z",
};
feed.config = {
  ...feed.config,
  country: "DE",
  shopUrl: "https://shop.example.test",
};

function setup() {
  const suggestions = [
    {
      productId: "lamp",
      field: "brand",
      value: "Lumen",
      evidence: "Lumen desk lamp",
      source: "description",
      status: "pending",
    },
  ];
  const request = vi.fn(async (path: string, body?: any, method?: string) => {
    if (path === "/api/merchant/feeds")
      return {
        shop,
        feeds: [
          {
            feed,
            fileUrl: "https://shop.example.test/feeds/google.xml",
            counts: {
              valid: 12,
              invalid: 1,
              deleted: 0,
              mapped: 12,
              surfaceErrors: 0,
              pendingSuggestions: suggestions.length,
            },
          },
        ],
      };
    if (path === "/api/merchant/feeds/google/suggestions") {
      if (method === "PUT") {
        suggestions[0].status = body.approve ? "approved" : "rejected";
        return { saved: 1 };
      }
      return { suggestions };
    }
    if (path === "/api/merchant/feeds/google/sync") return { queued: true };
    if (path === "/api/merchant/feeds/google")
      return {
        runs: [
          {
            id: 1,
            kind: "full",
            status: "succeeded",
            counts: { valid: 12 },
            startedAt: "2026-12-01T09:00:00Z",
          },
        ],
      };
    throw new Error(`unexpected ${path}`);
  });
  render(
    <QueryProvider scope="feeds-test">
      <LocaleProvider>
        <FeedsWorkspace request={request as any} categories={[]} canWrite />
      </LocaleProvider>
    </QueryProvider>,
  );
  return { request, suggestions };
}

it("lists feeds, opens one, publishes changes, approves a suggestion and shows its runs", async () => {
  const user = userEvent.setup();
  const { request, suggestions } = setup();
  expect(await screen.findByText("Google Shopping")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Settings" }));
  expect(
    await screen.findByRole("heading", { name: "Google Shopping" }),
  ).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Publish changes now" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith("/api/merchant/feeds/google/sync", {
      full: false,
    }),
  );
  await user.click(screen.getByRole("tab", { name: "Suggestions" }));
  expect(await screen.findByText("Lumen")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Approve" }));
  await waitFor(() => expect(suggestions[0].status).toBe("approved"));
  await user.click(screen.getByRole("tab", { name: "Last syncs" }));
  expect(await screen.findByText("valid: 12")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: /All feeds/ }));
  expect(await screen.findByRole("button", { name: /New feed/ })).toBeTruthy();
});
