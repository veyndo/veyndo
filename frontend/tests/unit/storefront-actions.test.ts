/** Public agent actions must reuse native mutations, serialize revisions and never disclose cart capabilities or place orders. */
import { expect, it, vi } from "vitest";
import {
  createStorefrontActions,
  registerStorefrontTools,
} from "../../src/storefront/shell/storefront-actions";

it("adds through the registered browser tool from an empty session and preserves concurrent additions", async () => {
  let current: any;
  const registered = new Map<string, any>();
  const request = vi.fn(
    async (_path: string, body: any, token?: string, method?: string) => {
      if (method !== "PUT") {
        expect(body).toEqual({ session: "browser-session" });
        return {
          status: "open",
          token: "private-cart",
          revision: 0,
          lineItems: [],
          price: {},
        };
      }
      expect(token).toBe("private-cart");
      expect(body.revision).toBe(current?.revision ?? 0);
      return {
        status: "open",
        token,
        revision: body.revision + 1,
        lineItems: body.items.map((item: any) => ({ ...item, label: item.id })),
        price: { currency: "EUR", totalPrice: 12 },
      };
    },
  );
  const review = vi.fn();
  const actions = createStorefrontActions({
    request: request as any,
    getCart: () => current,
    saveCart: (cart) => {
      current = cart;
    },
    reviewCheckout: review,
    session: "browser-session",
  });
  const dispose = registerStorefrontTools(
    {
      registerTool: (tool: any) => {
        registered.set(tool.name, tool);
      },
    },
    actions,
  );
  const add = registered.get("veyndo_add_product");
  for (const id of ["", " ", "x".repeat(201), 42]) {
    await expect(add.execute({ id, quantity: 1 })).rejects.toThrow();
  }
  expect(request).not.toHaveBeenCalled();
  const results = await Promise.all([
    add.execute({ id: "lamp", quantity: 1 }),
    add.execute({ id: "desk", quantity: 2 }),
    add.execute({ id: "lamp", quantity: 3 }),
  ]);
  expect(request).toHaveBeenCalledTimes(4);
  expect(current.lineItems).toEqual([
    { id: "lamp", label: "lamp", quantity: 4 },
    { id: "desk", label: "desk", quantity: 2 },
  ]);
  expect(current.revision).toBe(3);
  expect(JSON.stringify(results)).not.toContain("private-cart");
  expect(review).not.toHaveBeenCalled();
  const abort = new AbortController();
  abort.abort();
  await expect(
    add.execute({ id: "desk", quantity: 1 }, { signal: abort.signal }),
  ).rejects.toThrow();
  expect(request).toHaveBeenCalledTimes(4);
  dispose();
});

it("stops an aborted browser addition after cart creation and before adding items", async () => {
  const abort = new AbortController();
  const request = vi.fn(async () => {
    abort.abort();
    return {
      status: "open",
      token: "secret",
      revision: 0,
      lineItems: [],
      price: {},
    };
  });
  const save = vi.fn();
  const actions = createStorefrontActions({
    request: request as any,
    getCart: () => undefined,
    saveCart: save,
    reviewCheckout: vi.fn(),
  });
  await expect(
    actions.addProduct("desk", 1, { signal: abort.signal }),
  ).rejects.toThrow();
  expect(request).toHaveBeenCalledTimes(1);
  expect(save).not.toHaveBeenCalled();
});

it("serializes native cart updates and keeps the token and buyer out of results", async () => {
  let current: any = {
    id: "cart",
    token: "private-token",
    revision: 3,
    status: "open",
    buyer: { email: "private@example.test" },
    lineItems: [],
    price: { currency: "EUR", totalPrice: 0 },
  };
  const request = vi.fn(async (_: string, body: any, token?: string) => {
    expect(token).toBe("private-token");
    expect(body.revision).toBe(current.revision);
    return {
      ...current,
      revision: current.revision + 1,
      lineItems: body.items.map((i: any) => ({ ...i, label: "Product" })),
      price: { currency: "EUR", totalPrice: 12 },
    };
  });
  const actions = createStorefrontActions({
    request,
    getCart: () => current,
    saveCart: (c: any) => {
      current = c;
    },
    reviewCheckout: vi.fn(),
  });
  const results = await Promise.all([
    actions.updateCart({ items: [{ id: "lamp", quantity: 1 }] }),
    actions.updateCart({ items: [{ id: "lamp", quantity: 2 }] }),
  ]);
  expect(request).toHaveBeenCalledTimes(2);
  expect(current.revision).toBe(5);
  expect(JSON.stringify(results)).not.toContain("private-token");
  expect(JSON.stringify(results)).not.toContain("private@example.test");
  await expect(
    actions.updateCart({ items: [{ id: "lamp", quantity: -1 }] }),
  ).rejects.toThrow();
  expect(request).toHaveBeenCalledTimes(2);
});
it("registers scoped browser tools, unregisters on teardown and exposes checkout review only", async () => {
  const names = new Set<string>();
  const context = {
    registerTool: vi.fn((tool: any) => names.add(tool.name)),
    unregisterTool: vi.fn((name: string) => names.delete(name)),
  };
  const review = vi.fn();
  const actions = createStorefrontActions({
    request: vi.fn(),
    getCart: () => undefined,
    saveCart: vi.fn(),
    reviewCheckout: review,
  });
  const dispose = registerStorefrontTools(context, actions);
  expect([...names]).toEqual([
    "veyndo_search_catalog",
    "veyndo_get_cart",
    "veyndo_add_product",
    "veyndo_update_cart",
    "veyndo_review_checkout",
  ]);
  expect(
    [...names].some(
      (name) => name.includes("complete") || name.includes("payment"),
    ),
  ).toBe(false);
  await actions.reviewCheckout();
  expect(review).toHaveBeenCalledOnce();
  dispose();
  expect(names.size).toBe(0);
});
it("rejects negative additions and queued work from an abandoned shop", async () => {
  let active = true;
  let finish!: (cart: any) => void;
  const cart: any = {
    status: "open",
    revision: 1,
    token: "secret",
    lineItems: [{ id: "lamp", quantity: 4 }],
    price: { currency: "EUR", totalPrice: 4 },
  };
  const request = vi.fn(
    () =>
      new Promise<any>((resolve) => {
        finish = resolve;
      }),
  );
  const save = vi.fn();
  const actions = createStorefrontActions({
    request: request as any,
    getCart: () => cart,
    saveCart: save,
    reviewCheckout: vi.fn(),
    active: () => active,
  });
  await expect(actions.addProduct("lamp", -1)).rejects.toThrow();
  expect(request).not.toHaveBeenCalled();
  const first = actions.updateCart({ items: [{ id: "lamp", quantity: 1 }] });
  const second = actions.updateCart({ items: [] });
  await Promise.resolve();
  active = false;
  finish(cart);
  await expect(first).rejects.toThrow();
  await expect(second).rejects.toThrow();
  expect(request).toHaveBeenCalledTimes(1);
  expect(save).not.toHaveBeenCalled();
});
it("uses abortable registration and contains unavailable experimental APIs", async () => {
  let signal!: AbortSignal;
  const context = {
    registerTool: vi.fn((_tool: any, options: any) => {
      signal = options.signal;
      return Promise.reject(new Error("unsupported"));
    }),
  };
  const actions = createStorefrontActions({
    request: vi.fn(),
    getCart: () => undefined,
    saveCart: vi.fn(),
    reviewCheckout: vi.fn(),
  });
  const dispose = registerStorefrontTools(context, actions);
  await Promise.resolve();
  expect(signal.aborted).toBe(true);
  dispose();
});
it("starts a fresh cart after purchase and serializes configuration before adding the product", async () => {
  let current: any = {
    status: "completed",
    token: "old",
    revision: 8,
    lineItems: [],
    price: {},
  };
  const request = vi.fn(async (path: string, body: any, token?: string) => {
    if (body.session) {
      expect(token).toBe("old");
      return {
        status: "open",
        token: "new",
        revision: 0,
        lineItems: [],
        price: {},
      };
    }
    expect(token).toBe("new");
    expect(body.revision).toBe(path.endsWith("/configure") ? 0 : 1);
    if (path.endsWith("/configure"))
      return {
        ...current,
        status: "open",
        token: "new",
        revision: 1,
        configuration: body.fields,
      };
    return { ...current, revision: 2, lineItems: body.items };
  });
  const actions = createStorefrontActions({
    request: request as any,
    getCart: () => current,
    saveCart: (next) => {
      current = next;
    },
    reviewCheckout: vi.fn(),
    session: "test-session",
  });
  await Promise.all([
    actions.configureProduct("furniture", "desk", { width: 260 }),
    actions.addProduct("desk", 1),
  ]);
  expect(request.mock.calls.map(([path]) => path)).toEqual([
    "/store-api/checkout/cart",
    "/store-api/apps/furniture/configure",
    "/store-api/checkout/cart",
  ]);
  expect(current.configuration).toEqual({ width: 260 });
  expect(current.revision).toBe(2);
  expect(current.lineItems).toEqual([{ id: "desk", quantity: 1 }]);
});
it("does not repeat a conflicting configuration or write its result into an abandoned shop", async () => {
  let active = true;
  const current: any = { status: "open", token: "cart", revision: 1 };
  const save = vi.fn();
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("Conflict"))
    .mockImplementationOnce(async () => {
      active = false;
      return current;
    });
  const actions = createStorefrontActions({
    request,
    getCart: () => current,
    saveCart: save,
    reviewCheckout: vi.fn(),
    active: () => active,
  });
  await expect(
    actions.configureProduct("furniture", "desk", {}),
  ).rejects.toThrow("Conflict");
  expect(request).toHaveBeenCalledTimes(1);
  await expect(
    actions.configureProduct("furniture", "desk", {}),
  ).rejects.toThrow();
  expect(save).not.toHaveBeenCalled();
});

it("continues the original completed cart capability without exposing it to agents", async () => {
  const previous: any = {
    status: "completed",
    token: "original-private-token",
    id: "paid-cart",
  };
  const next: any = {
    status: "open",
    token: "new-private-token",
    revision: 1,
    lineItems: [],
    price: { totalPrice: 0, currency: "EUR" },
  };
  const request = vi
    .fn()
    .mockResolvedValueOnce(next)
    .mockResolvedValueOnce({
      ...next,
      lineItems: [{ id: "desk", quantity: 1 }],
    });
  const actions = createStorefrontActions({
    request,
    getCart: () => previous,
    saveCart: vi.fn(),
    reviewCheckout: vi.fn(),
    session: "same-browser",
  });
  const result = await actions.addProduct("desk", 1);
  expect(request).toHaveBeenNthCalledWith(
    1,
    "/store-api/checkout/cart",
    { session: "same-browser" },
    "original-private-token",
  );
  expect(request.mock.calls[1][2]).toBe("new-private-token");
  expect(JSON.stringify(result)).not.toContain("private-token");
});

it("lets a command wait for the cart that is being opened and for the commands before it", async () => {
  let current: any;
  let open!: (cart: any) => void;
  const opening = new Promise<any>((done) => (open = done));
  const cart = (revision: number, more = {}) => ({
    id: "cart",
    status: "open",
    token: "private-cart",
    revision,
    lineItems: [],
    price: { currency: "EUR" },
    ...more,
  });
  const calls: string[] = [];
  const request = vi.fn(async (path: string, body: any) => {
    calls.push(`${path}@${body.revision}`);
    return path.endsWith("currency")
      ? cart(body.revision + 1, { price: { currency: body.currency } })
      : cart(body.revision + 1, {
          price: current.price,
          lineItems: body.items.map((i: any) => ({ ...i, label: i.id })),
        });
  });
  const actions = createStorefrontActions({
    request: request as any,
    getCart: () => current,
    saveCart: (next) => {
      current = next;
    },
    reviewCheckout: () => {},
    opening: () => opening,
  });
  const currency = actions.changeCurrency("USD");
  const added = actions.addProduct("coat", 1);
  await Promise.resolve();
  expect(request).not.toHaveBeenCalled();
  open(cart(4));
  await currency;
  expect((await added).currency).toBe("USD");
  expect(calls).toEqual([
    "/store-api/checkout/currency@4",
    "/store-api/checkout/cart@5",
  ]);
  expect(current.lineItems).toHaveLength(1);
});
