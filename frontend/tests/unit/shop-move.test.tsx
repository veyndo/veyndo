/** Moving a shop: the owner freezes with the second factor, hands over with the arrival code and reads what stayed; the operator sends an archive in pieces and opens it with the code of the source. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import MoveSettings from "../../../components/shop/ui/admin/settings/MoveSettings";
import type { Moves } from "../../../components/shop/ui/admin/settings/move-types";
import PlatformMoves from "../../src/platform/PlatformMoves";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { moveErrors } from "../../src/shared/i18n/move-errors-i18n";
import { moveWords } from "../../src/shared/i18n/move-i18n";

/** The test page has files without a reader of their own; the browser's reads the same bytes. */
const textOf = (blob: Blob) =>
  new Promise<string>((done, failed) => {
    const reader = new FileReader();
    reader.onload = () => done(reader.result as string);
    reader.onerror = () => failed(reader.error);
    reader.readAsText(blob);
  });
beforeEach(() => {
  Object.defineProperty(Blob.prototype, "text", {
    configurable: true,
    value(this: Blob) {
      return textOf(this);
    },
  });
});
afterEach(() => vi.unstubAllGlobals());

const KEY = `${"ab".repeat(32)}-01020304`;
const still: Moves = {
  status: "active",
  owner: true,
  moves: [],
  arrival: null,
};
const ready: Moves = {
  ...still,
  status: "moving",
  moves: [
    {
      id: "m1",
      state: "ready",
      digest: "f".repeat(64),
      error: null,
      owed: { obligation: 14, payout: 1 },
      openingCode: null,
      deleteAfter: null,
      deletedAt: null,
      deletion: null,
    },
  ],
};
/** A server that answers the list with what the last operation left. */
function server(first: Moves, after: Record<string, Moves | Error> = {}) {
  let now = first;
  return vi.fn(async (path: string, body?: unknown) => {
    if (body === undefined) return now;
    const next = after[path];
    if (next instanceof Error) throw next;
    if (next) now = next;
    return {};
  });
}
const show = (request: ReturnType<typeof server>, onDownload = vi.fn()) =>
  render(<MoveSettings request={request} onDownload={onDownload} />, {
    wrapper: LocaleProvider,
  });

it("freezes the shop only after a second confirmation, with the key, the days and the code", async () => {
  const request = server(still, { "/api/shop-moves": ready }),
    user = userEvent.setup();
  show(request);
  await user.type(
    await screen.findByLabelText(/Key of the target installation/),
    KEY,
  );
  await user.type(
    screen.getByLabelText(/Code of your second factor/),
    "123456",
  );
  await user.click(screen.getByRole("button", { name: "Freeze and pack" }));
  expect(request).not.toHaveBeenCalledWith(
    "/api/shop-moves",
    expect.anything(),
  );
  const asked = screen.getByRole("dialog", { name: "Freeze the shop now?" });
  await user.click(
    within(asked).getByRole("button", { name: "Freeze and pack" }),
  );
  expect(await screen.findByText("The archive is ready")).toBeVisible();
  expect(request).toHaveBeenCalledWith("/api/shop-moves", {
    targetKey: KEY,
    retentionDays: 30,
    code: "123456",
  });
});

it("says why the server refused and keeps the key", async () => {
  const request = server(still, {
      "/api/shop-moves": new Error("The code of your second factor is wrong."),
    }),
    user = userEvent.setup();
  show(request);
  const key = await screen.findByLabelText(/Key of the target installation/);
  await user.type(key, KEY);
  await user.type(
    screen.getByLabelText(/Code of your second factor/),
    "000000",
  );
  await user.click(screen.getByRole("button", { name: "Freeze and pack" }));
  await user.click(
    within(screen.getByRole("dialog")).getByRole("button", {
      name: "Freeze and pack",
    }),
  );
  expect(
    await screen.findByText("The code of your second factor is wrong."),
  ).toBeVisible();
  expect(key).toHaveValue(KEY);
  expect(screen.getByLabelText(/Code of your second factor/)).toHaveValue("");
});

it("shows what the archive holds, loads it and hands the shop over with the arrival code", async () => {
  const gone: Moves = {
    ...ready,
    status: "moved",
    moves: [
      {
        ...ready.moves[0],
        state: "confirmed",
        openingCode: "OPEN-1",
        deleteAfter: "2027-01-22T10:00:00Z",
      },
    ],
  };
  const request = server(ready, { "/api/shop-moves/m1/confirm": gone }),
    download = vi.fn(async () => undefined),
    user = userEvent.setup();
  show(request, download);
  expect(
    await screen.findByLabelText("Fingerprint of the archive"),
  ).toHaveValue("f".repeat(64));
  expect(screen.getByText("Open obligations: 14")).toBeVisible();
  // A frozen shop is not moved a second time.
  expect(screen.queryByLabelText(/Key of the target/)).toBeNull();
  await user.click(screen.getByRole("button", { name: "Load the archive" }));
  expect(download).toHaveBeenCalledWith("/api/shop-moves/m1/archive");
  await user.type(
    screen.getByLabelText(/Arrival code of the target/),
    " ARRIVED-1 ",
  );
  await user.click(screen.getByRole("button", { name: "Hand the shop over" }));
  expect(
    await screen.findByLabelText("Opening code for the target"),
  ).toHaveValue("OPEN-1");
  expect(request).toHaveBeenCalledWith("/api/shop-moves/m1/confirm", {
    arrivalCode: "ARRIVED-1",
  });
  expect(
    screen.queryByRole("button", { name: "Take the move back" }),
  ).toBeNull();
  expect(screen.queryByLabelText(/Key of the target/)).toBeNull();
});

it("takes a move back before the shop is handed over", async () => {
  const request = server(ready, {
      "/api/shop-moves/m1/cancel": {
        ...still,
        moves: [{ ...ready.moves[0], state: "cancelled" }],
      },
    }),
    user = userEvent.setup();
  show(request);
  await user.click(
    await screen.findByRole("button", { name: "Take the move back" }),
  );
  expect(await screen.findByText("Taken back")).toBeVisible();
  expect(screen.getByLabelText(/Key of the target/)).toBeVisible();
});

it("lets a colleague read the state and change nothing", async () => {
  show(server({ ...ready, owner: false }));
  expect(
    await screen.findByText("Only the owner can move the shop."),
  ).toBeVisible();
  for (const name of ["Hand the shop over", "Take the move back"])
    expect(screen.queryByRole("button", { name })).toBeNull();
});

it("reads the deletion of the locked copy from its proof", async () => {
  show(
    server({
      ...still,
      status: "moved",
      moves: [
        {
          ...ready.moves[0],
          state: "deleted",
          deletedAt: "2027-01-22T10:00:00Z",
          deletion: { tables: { orders: 3, payments: 2 } },
        },
      ],
    }),
  );
  expect(
    await screen.findByText(/5 rows in 2 tables\. None is left\./),
  ).toBeVisible();
});

it("lists at the target what has to be connected again and builds the pages", async () => {
  const request = server({
    ...still,
    arrival: {
      id: "m1",
      pages: true,
      steps: [
        { kind: "payment", ref: "a", label: "stripe", done: false },
        { kind: "webhook", ref: "b", label: "Warehouse", done: true },
        { kind: "address", ref: "c", label: "shop.example", done: null },
      ],
    },
  });
  const user = userEvent.setup();
  show(request);
  const row = (name: string) => screen.getByText(name).closest("li")!;
  await screen.findByText("What stayed behind");
  expect(row("stripe")).toHaveTextContent("To do");
  expect(row("Warehouse")).toHaveTextContent("Connected");
  expect(row("shop.example")).toHaveTextContent("Set up anew if you need it");
  await user.click(screen.getByRole("button", { name: "Build the pages" }));
  expect(request).toHaveBeenCalledWith("/api/shop-moves/pages", {});
});

/** A platform that takes pieces of eight bytes; one of them is already here. */
function platform(move: object) {
  const calls: { path: string; method: string; body: unknown }[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (path: string, init: RequestInit = {}) => {
      const method = init.method ?? "GET";
      const body =
        init.body instanceof Blob
          ? await init.body.text()
          : init.body
            ? JSON.parse(init.body as string)
            : undefined;
      calls.push({ path, method, body });
      const answer =
        method === "GET"
          ? { targetKey: KEY, moves: [move] }
          : {
              shop: "atelier",
              id: "m1",
              state: "receiving",
              pieceSize: 8,
              pieces: 1,
            };
      return new Response(JSON.stringify(answer), { status: 200 });
    }),
  );
  return calls;
}
const arrived = {
  shop: "atelier",
  id: "m1",
  direction: "in",
  state: "arrived",
  name: "Atelier",
  digest: "f".repeat(64),
  error: null,
  createdAt: "2026-12-22T10:00:00Z",
  deleteAfter: null,
  deletedAt: null,
  deletion: null,
  arrivalCode: "ARRIVED-1",
  owed: { payment: 1 },
};

it("sends the pieces that are missing and then has the archive checked", async () => {
  const calls = platform(arrived),
    user = userEvent.setup();
  render(<PlatformMoves token="t" />, { wrapper: LocaleProvider });
  expect(await screen.findByTestId("installation-key")).toHaveTextContent(KEY);
  const text = '{"shop":"atelier"}\nsealed';
  await user.upload(
    screen.getByLabelText(/^Archive/),
    new File([text], "atelier.veyndo-move"),
  );
  await user.type(screen.getByLabelText(/Fingerprint/), "f".repeat(64));
  await user.type(
    screen.getByLabelText(/E-mail address of the owner/),
    "owner@example.test",
  );
  await user.click(screen.getByRole("button", { name: "Send and check" }));
  const at = "/api/platform/shop-moves/atelier/m1";
  await waitFor(() =>
    expect(calls.some((c) => c.path === `${at}/check`)).toBe(true),
  );
  expect(calls.filter((c) => c.method !== "GET")).toEqual([
    {
      path: "/api/platform/shop-moves",
      method: "POST",
      body: {
        header: '{"shop":"atelier"}',
        size: text.length,
        digest: "f".repeat(64),
        ownerEmail: "owner@example.test",
      },
    },
    { path: `${at}/pieces/1`, method: "PUT", body: text.slice(8, 16) },
    { path: `${at}/pieces/2`, method: "PUT", body: text.slice(16, 24) },
    { path: `${at}/pieces/3`, method: "PUT", body: text.slice(24) },
    { path: `${at}/check`, method: "POST", body: {} },
  ]);
});

it("sends nothing of a file that is not an archive", async () => {
  const calls = platform(arrived),
    user = userEvent.setup();
  render(<PlatformMoves token="t" />, { wrapper: LocaleProvider });
  await user.upload(
    await screen.findByLabelText(/^Archive/),
    new File(["name;price"], "products.csv"),
  );
  await user.type(screen.getByLabelText(/Fingerprint/), "f");
  await user.type(
    screen.getByLabelText(/E-mail address of the owner/),
    "owner@example.test",
  );
  await user.click(screen.getByRole("button", { name: "Send and check" }));
  expect(
    await screen.findByText("This file is not the archive of a shop."),
  ).toBeVisible();
  expect(calls.every((c) => c.method === "GET")).toBe(true);
});

it("opens an arrived shop with the code of the source and removes it only by its ID", async () => {
  const calls = platform(arrived),
    user = userEvent.setup();
  render(<PlatformMoves token="t" />, { wrapper: LocaleProvider });
  expect(
    await screen.findByLabelText("Arrival code for the source"),
  ).toHaveValue("ARRIVED-1");
  await user.type(
    screen.getByLabelText(/Opening code of the source/),
    "OPEN-1",
  );
  await user.click(screen.getByRole("button", { name: "Open the shop" }));
  await waitFor(() =>
    expect(calls).toContainEqual({
      path: "/api/platform/shop-moves/atelier/m1/open",
      method: "POST",
      body: { openingCode: "OPEN-1" },
    }),
  );
  await user.click(
    screen.getByRole("button", { name: "Remove the arrived shop" }),
  );
  const dialog = screen.getByRole("dialog");
  const remove = within(dialog).getByRole("button", {
    name: "Remove the arrived shop",
  });
  expect(remove).toBeDisabled();
  await user.type(within(dialog).getByRole("textbox"), "atelier");
  await user.click(remove);
  await waitFor(() =>
    expect(calls).toContainEqual({
      path: "/api/platform/shop-moves/atelier/m1/discard",
      method: "POST",
      body: { confirmShopId: "atelier" },
    }),
  );
});

it("tells the operator of the source until when the locked copy stays", async () => {
  platform({
    ...arrived,
    direction: "out",
    state: "confirmed",
    arrivalCode: null,
    deleteAfter: "2027-01-22T10:00:00Z",
  });
  render(<PlatformMoves token="t" />, { wrapper: LocaleProvider });
  expect(
    await screen.findByText(/The locked copy stays here until 22 Jan/),
  ).toBeVisible();
  expect(
    screen.queryByRole("button", { name: "Remove the arrived shop" }),
  ).toBeNull();
});

it("has every word and every refusal in four languages with the same places", () => {
  const places = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
  for (const [key, all] of [
    ...Object.entries(moveWords),
    ...Object.entries(moveErrors),
  ]) {
    expect(all, key).toHaveLength(4);
    for (const text of all) {
      expect(text.trim(), key).not.toBe("");
      expect(places(text), key).toEqual(places(all[0]));
    }
  }
});
