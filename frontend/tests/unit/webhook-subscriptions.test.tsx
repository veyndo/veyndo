/** Merchant webhooks: add an endpoint (secret shown once), send a test, pause, rotate, read and replay the delivery log, delete; read-only users only see the list. */
import { QueryProvider } from "../../src/kit/query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import WebhookSubscriptions from "../../../components/apps/ui/admin/developer/WebhookSubscriptions";

const hook = {
  id: "orders",
  name: "Order hook",
  url: "https://hooks.example.test/orders",
  events: ["order.placed"],
  active: true,
  revision: 2,
  secretFingerprint: "ab12",
};

function setup(permissions: string[]) {
  const calls: [string, any, string | undefined][] = [];
  const request = vi.fn(async (path: string, body?: any, method?: string) => {
    calls.push([path, body, method]);
    if (path === "/api/auth/access") return { permissions };
    if (path === "/api/merchant/webhooks" && method === "POST")
      return { secret: "whsec_created" };
    if (path === "/api/merchant/webhooks") return { elements: [hook] };
    if (path === "/api/merchant/webhooks/orders/rotate-secret")
      return { secret: "whsec_rotated" };
    if (path === "/api/merchant/webhooks/orders/deliveries")
      return {
        handoffs: [
          {
            eventId: 7,
            kind: "order.placed",
            state: "failed",
            attempts: 3,
            error: "timeout",
          },
          {
            eventId: 8,
            kind: "order.paid",
            state: "mystery",
            attempts: 1,
            error: null,
          },
        ],
        deliveries: [
          { id: "d-1", state: "completed", attempts: 1, result: null },
        ],
      };
    if (path === "/api/merchant/webhooks/orders/deliveries/7/replay")
      throw new Error("replay refused");
    return {};
  });
  render(
    <QueryProvider scope="webhooks-test">
      <LocaleProvider>
        <WebhookSubscriptions request={request as any} />
      </LocaleProvider>
    </QueryProvider>,
  );
  return { request, calls };
}

it("adds, tests, pauses, rotates, replays and deletes a webhook", async () => {
  const user = userEvent.setup();
  const { request, calls } = setup(["developer.read", "developer.manage"]);
  expect(await screen.findByText("Order hook")).toBeTruthy();

  await user.type(screen.getByLabelText("Name"), "Warehouse");
  await user.type(
    screen.getByLabelText("Endpoint URL"),
    "https://warehouse.example.test/in",
  );
  const kinds = screen.getByLabelText(/Event kinds/);
  await user.clear(kinds);
  await user.type(kinds, "order.placed, order.paid ,");
  await user.click(screen.getByRole("button", { name: "Add webhook" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/webhooks",
      {
        name: "Warehouse",
        url: "https://warehouse.example.test/in",
        events: ["order.placed", "order.paid"],
      },
      "POST",
    ),
  );
  expect(
    ((await screen.findByLabelText("Signing secret")) as HTMLInputElement)
      .value,
  ).toBe("whsec_created");
  await user.click(screen.getByRole("button", { name: "Hide secret" }));
  expect(screen.queryByLabelText("Signing secret")).toBeNull();

  await user.click(screen.getByRole("button", { name: "Send test" }));
  expect(
    await screen.findByText("A signed webhook.test delivery is queued."),
  ).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Pause" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/webhooks/orders",
      {
        name: "Order hook",
        url: "https://hooks.example.test/orders",
        events: ["order.placed"],
        active: false,
        revision: 2,
      },
      "PUT",
    ),
  );

  await user.click(screen.getByRole("button", { name: "Rotate secret" }));
  await waitFor(() =>
    expect(
      (screen.getByLabelText("Signing secret") as HTMLInputElement).value,
    ).toBe("whsec_rotated"),
  );

  await user.click(screen.getByRole("button", { name: "Delivery log" }));
  expect(await screen.findByText("Send attempts")).toBeTruthy();
  expect(screen.getByText("Failed")).toBeTruthy();
  expect(screen.getAllByText("Queued").length).toBeGreaterThan(0);
  const replay = screen.getAllByRole("button", { name: "Replay" });
  expect(replay).toHaveLength(1);
  await user.click(replay[0]);
  expect(await screen.findByText("replay refused")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Delete" }));
  const dialog = await screen.findByRole("dialog");
  expect(
    within(dialog).getByText("No further events are sent to this endpoint."),
  ).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: "Delete" }));
  await waitFor(() =>
    expect(calls).toContainEqual([
      "/api/merchant/webhooks/orders?revision=2",
      undefined,
      "DELETE",
    ]),
  );
});

it("shows the list without management actions to read-only users and nothing without read rights", async () => {
  setup(["developer.read"]);
  expect(await screen.findByText("Order hook")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Send test" })).toBeNull();
  expect(
    screen.getByText(/Managing webhooks requires developer.manage/),
  ).toBeTruthy();
});

it("renders nothing without developer.read", async () => {
  const { request } = setup([]);
  await waitFor(() => expect(request).toHaveBeenCalledWith("/api/auth/access"));
  expect(screen.queryByText("Webhooks")).toBeNull();
});
