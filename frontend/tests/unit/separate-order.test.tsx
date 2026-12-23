/** An offer that is ordered on its own starts a second cart after a question; the cart of the shopper waits and can be taken up again. */
import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { signIn, signOut } from "../../src/shared/commerce/browser-carts";
import { lineKey } from "../../src/shared/commerce/cart-offers";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import {
  offerErrors,
  ORDERED_ALONE,
} from "../../src/shared/i18n/offer-errors-i18n";
import { addToCart } from "../../src/storefront/shell/cart-commands";
import SeparateOrderDialog from "../../src/storefront/shell/SeparateOrderDialog";
import {
  separateOrderText,
  separateOrderWords,
} from "../../src/storefront/shell/separate-order-i18n";
import { createStorefrontActions } from "../../src/storefront/shell/storefront-actions";
import { useSeparateOrder } from "../../src/storefront/shell/useSeparateOrder";
import WaitingCarts from "../../src/storefront/shell/WaitingCarts";
import type { Cart } from "../../src/shared/api/shop-api";

const KEY = "rac-cart:unit-shop",
  WAITING = KEY + ":waiting";
const part = (lineId: string) => ({
  lineId,
  offerId: "offer:course@1.0.0",
  offerVersion: 1,
});
type Line = {
  id: string;
  quantity: number;
  offer?: ReturnType<typeof part>;
};
const course: Line[] = [
  { id: "kit", quantity: 1, offer: part("goods") },
  { id: "access", quantity: 1, offer: part("access") },
];

/** A shop that keeps carts by token and refuses an offer of several parts beside anything else. */
let carts: Map<string, Cart>;
/** What the shop answers instead while it cannot be asked. */
let trouble: Error | undefined;
const answer = (status: number, message: string) =>
  Object.assign(new Error(message), { status });
/** A sign-in gives every cart that is named another token; a sign-out ends them. */
const follow = (tokens: string[], customerId?: string) =>
  tokens.map((token) => {
    const cart = { ...carts.get(token)!, token: `${token}+`, customerId };
    carts.delete(token);
    if (customerId) carts.set(cart.token, cart as Cart);
    return cart;
  });
const view = (token: string, lines: Line[], status = "open") =>
  ({
    id: "id-" + token,
    token,
    status,
    revision: 0,
    lineItems: lines,
    price: { currency: "EUR", totalPrice: 25 * lines.length },
  }) as unknown as Cart;
const alone = () =>
  Object.assign(new Error(offerErrors[ORDERED_ALONE][0]), {
    diagnostic: ORDERED_ALONE,
  });
const answers = vi.hoisted(() => ({ shopApi: vi.fn() }));
vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<object>()),
  shopApi: answers.shopApi,
}));
beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("rac-locale", "en-GB");
  carts = new Map();
  trouble = undefined;
  answers.shopApi.mockReset();
  answers.shopApi.mockImplementation(
    async (
      path: string,
      body?: {
        items?: (Line & { referencedId?: string })[];
        waitingCarts?: string[];
        unitId?: string;
        purchaseOrder?: string;
      },
      token = "",
      method?: string,
    ) => {
      if (trouble) throw trouble;
      if (path.endsWith("/login") || path.endsWith("/logout")) {
        const known = body!.waitingCarts!.filter((one) => carts.has(one));
        const buyer = path.endsWith("/login") ? "ada" : undefined;
        const [open, ...waiting] = follow([token, ...known], buyer);
        return { ...open, waitingCarts: waiting.map((cart) => cart.token) };
      }
      if (path.endsWith("/cart") && body && !method) {
        const opened = view(`cart-${carts.size + 1}`, []);
        carts.set(opened.token, opened);
        return opened;
      }
      const cart = carts.get(token);
      if (!cart) throw answer(404, "Cart not found");
      if (path.endsWith("/b2b/select")) {
        const { unitId, purchaseOrder } = body!;
        const next = { ...cart, b2b: { unitId, purchaseOrder } } as Cart;
        carts.set(token, next);
        return next;
      }
      if (!body) return cart;
      const sent = (body.items ?? []).map(({ referencedId, ...line }) => ({
        ...line,
        id: referencedId ?? line.id,
      }));
      const lines: Line[] = method ? sent : [...cart.lineItems, ...sent];
      if (lines.some((l) => l.offer) && lines.some((l) => !l.offer))
        throw alone();
      const next = { ...cart, ...view(token, lines), b2b: cart.b2b };
      carts.set(token, next);
      return next;
    },
  );
});

/** The shopper's storefront with this cart open. */
function shopper(lines: Line[]) {
  const first = view("mine", lines);
  carts.set("mine", first);
  let cart: Cart | undefined = first;
  const save = vi.fn((next: Cart) => {
    cart = next;
    rerender();
  });
  const { result, rerender } = renderHook(() =>
    useSeparateOrder({
      cart,
      save,
      cartKey: KEY,
      session: "unit",
      locale: "en-GB",
    }),
  );
  return { result, save, open: () => cart! };
}
const lamp = (cart: Cart) =>
  addToCart(cart, [{ referencedId: "lamp", quantity: 1 }]);
const names = (cart: Cart) => cart.lineItems.map((line) => line.id);

it("asks before it starts a second order, and keeps the cart of the shopper", async () => {
  const { result, save, open } = shopper(course);
  let added: Promise<boolean>;
  await act(async () => {
    added = result.current.add(() => lamp(open()), lamp);
    await Promise.resolve();
  });
  expect(result.current.question).toBeDefined();
  expect([carts.size, save.mock.calls.length]).toEqual([1, 0]);

  await act(() => result.current.start());
  expect(await added!).toBe(true);
  expect(result.current.question).toBeUndefined();
  expect(names(open())).toEqual(["lamp"]);
  expect(result.current.waiting.map((c) => c.token)).toEqual(["mine"]);
  expect(names(carts.get("mine")!)).toEqual(["kit", "access"]);
  expect(JSON.parse(localStorage.getItem(WAITING)!)).toEqual(["mine"]);

  // Taking the first cart up again lets the second one wait.
  act(() => result.current.open(result.current.waiting[0]));
  expect(open().token).toBe("mine");
  expect(result.current.waiting.map((c) => c.token)).toEqual(["cart-2"]);
});

it("leaves everything as it was when the shopper declines, and says why nothing was added", async () => {
  const { result, save, open } = shopper([{ id: "lamp", quantity: 1 }]);
  const course = (cart: Cart) =>
    addToCart(cart, [{ referencedId: "kit", quantity: 1, offer: part("a") }]);
  let added: Promise<unknown>;
  await act(async () => {
    added = result.current.add(() => course(open()), course).catch((e) => e);
    await Promise.resolve();
  });
  act(() => result.current.question!.dismiss());
  expect(((await added!) as Error).message).toBe(offerErrors[ORDERED_ALONE][0]);
  expect([carts.size, save.mock.calls.length]).toEqual([1, 0]);
  expect(result.current.question).toBeUndefined();
  expect(localStorage.getItem(WAITING)).toBeNull();
});

it("passes every other refusal on without a question", async () => {
  const { result } = shopper(course);
  const sold = () => Promise.reject(new Error("Insufficient stock"));
  await expect(result.current.add(sold, lamp)).rejects.toThrow("stock");
  expect(result.current.question).toBeUndefined();
});

it("keeps the open cart when the second one cannot take what was chosen", async () => {
  const { result, save, open } = shopper(course);
  await act(async () => {
    void result.current
      .add(
        () => lamp(open()),
        () => Promise.reject(new Error("Insufficient stock")),
      )
      .catch(() => {});
    await Promise.resolve();
  });
  await act(() =>
    expect(result.current.start()).rejects.toThrow("Insufficient stock"),
  );
  expect(result.current.question).toBeDefined();
  expect([save.mock.calls.length, result.current.waiting.length]).toEqual([
    0, 0,
  ]);
});

it("continues with the waiting cart after an order, and forgets one that is no longer open", async () => {
  localStorage.setItem(
    WAITING,
    JSON.stringify(["gone", "done", "empty", "kept"]),
  );
  carts.set("done", view("done", course, "completed"));
  carts.set("empty", view("empty", []));
  carts.set("kept", view("kept", course));
  const { result } = shopper([{ id: "lamp", quantity: 1 }]);
  await vi.waitFor(() =>
    expect(result.current.waiting.map((c) => c.token)).toEqual(["kept"]),
  );
  expect(JSON.parse(localStorage.getItem(WAITING)!)).toEqual(["kept"]);
  let next: Cart;
  await act(async () => void (next = await result.current.next("mine")));
  expect(next!.token).toBe("kept");
  expect([result.current.waiting, localStorage.getItem(WAITING)]).toEqual([
    [],
    null,
  ]);
  await act(async () => void (next = await result.current.next("kept")));
  expect(next!.lineItems).toEqual([]);
});

it("keeps a waiting cart while the shop cannot be asked for it", async () => {
  localStorage.setItem(WAITING, JSON.stringify(["kept"]));
  carts.set("kept", view("kept", course));
  trouble = answer(503, "Database capacity busy; retry later");
  const { result, open } = shopper([{ id: "lamp", quantity: 1 }]);
  await vi.waitFor(() => expect(answers.shopApi).toHaveBeenCalled());
  await act(() => Promise.resolve());
  expect(JSON.parse(localStorage.getItem(WAITING)!)).toEqual(["kept"]);
  // It is still there after another cart was put away, and shows as soon as the shop answers.
  trouble = undefined;
  act(() => result.current.open(view("other", [])));
  expect(open().token).toBe("other");
  expect(JSON.parse(localStorage.getItem(WAITING)!)).toEqual(["mine", "kept"]);
  await vi.waitFor(() =>
    expect(result.current.waiting.map((c) => c.token)).toEqual([
      "mine",
      "kept",
    ]),
  );
});

it("lets the waiting cart follow the buyer who signs in, and forgets it with the sign-out", async () => {
  localStorage.setItem(WAITING, JSON.stringify(["kept", "gone"]));
  carts.set("kept", view("kept", course));
  const { result, save } = shopper([{ id: "lamp", quantity: 1 }]);
  await vi.waitFor(() => expect(result.current.waiting.length).toBe(1));
  await act(async () => save(await signIn("ada@example.test", "word", "mine")));
  await vi.waitFor(() =>
    expect(result.current.waiting.map((c) => [c.token, c.customerId])).toEqual([
      ["kept+", "ada"],
    ]),
  );
  expect(JSON.parse(localStorage.getItem(WAITING)!)).toEqual(["kept+"]);

  await act(async () => {
    await signOut("mine+");
    save(view("fresh", []));
  });
  expect(answers.shopApi).toHaveBeenLastCalledWith(
    "/store-api/account/logout",
    { waitingCarts: ["kept+"] },
    "mine+",
  );
  expect([result.current.waiting, localStorage.getItem(WAITING)]).toEqual([
    [],
    null,
  ]);
});

it("buys the second order for the same company as the first", async () => {
  const { result, save, open } = shopper(course);
  const company = { unitId: "berlin", purchaseOrder: "PO 7" };
  act(() => save({ ...open(), b2b: company } as Cart));
  await act(async () => {
    void result.current.add(() => lamp(open()), lamp);
    await Promise.resolve();
  });
  await act(() => result.current.start());
  expect(names(open())).toEqual(["lamp"]);
  expect(open().b2b).toEqual(company);
});

it("adds an ordinary article beside the same product of an offer, and names the line it changes", async () => {
  let cart = view("mine", [{ id: "kit", quantity: 1, offer: part("goods") }]);
  const sent: Line[][] = [];
  const actions = createStorefrontActions({
    request: (async (_path: string, body: { items: Line[] }) => {
      sent.push(body.items);
      return (cart = view("mine", body.items));
    }) as never,
    getCart: () => cart,
    saveCart: () => {},
    reviewCheckout: () => {},
  });
  const offered = { id: "kit", quantity: 1, offer: part("goods") };
  await actions.addProduct("kit", 2);
  expect(sent.at(-1)).toEqual([offered, { id: "kit", quantity: 2 }]);
  expect(cart.lineItems.map(lineKey)).toEqual(["kit/goods", "kit"]);
  await actions.setQuantity("kit", 1);
  expect(sent.at(-1)).toEqual([offered, { id: "kit", quantity: 1 }]);
  await actions.setQuantity("kit/goods", 0);
  expect(sent.at(-1)).toEqual([{ id: "kit", quantity: 1 }]);
});

it("words the question and the waiting cart in four languages", async () => {
  const seen = new Set<string>();
  for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"] as const) {
    localStorage.setItem("rac-locale", locale);
    const start = vi.fn(async () => {}),
      open = vi.fn(),
      dismiss = vi.fn();
    const shown = render(
      <LocaleProvider>
        <WaitingCarts carts={[view("kept", course)]} onOpen={open} />
        <SeparateOrderDialog
          question={{ host: undefined, dismiss }}
          onStart={start}
        />
      </LocaleProvider>,
    );
    const button = (key: keyof typeof separateOrderWords) =>
      screen.getByRole("button", { name: separateOrderText(key) });
    expect(
      screen.getByRole("dialog", { name: separateOrderText("title") }),
    ).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/[{}]/);
    await userEvent.click(button("open"));
    await userEvent.click(button("start"));
    await userEvent.click(button("keep"));
    expect([open, start, dismiss].map((f) => f.mock.calls.length)).toEqual([
      1, 1, 1,
    ]);
    seen.add(separateOrderText("why") + offerErrors[ORDERED_ALONE]);
    shown.unmount();
  }
  expect(seen.size).toBe(4);
  for (const translations of Object.values(separateOrderWords))
    expect(translations).toHaveLength(4);
});
