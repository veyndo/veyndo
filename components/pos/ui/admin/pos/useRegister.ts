/** Register commands share authenticated Studio transport and persist only the cart capability locally. */
import { useCallback, useEffect, useRef, useState } from "react";
import { usePosText } from "./pos-i18n";
import type { ApiRequestFn as RequestFn } from "../../../../../frontend/src/shared/api/types";
import type { Channel } from "../../../../marketing/ui/admin/channels/channel-model";
import type { PosCart, PosOrder, PosProduct } from "./pos-model";
import {
  sentLine,
  withProduct,
  keepsQuantity,
  withQuantity,
} from "../../../../../frontend/src/shared/commerce/cart-offers";
import type { OfferCartItemPayload } from "../../../../../frontend/src/shared/commerce/offer-model";
const cartItems = (lines: PosCart["lineItems"]) =>
  lines.map((line) => ({ ...line, id: line.referencedId ?? line.id }));
export function useRegister(
  request: RequestFn,
  channel: Channel,
  workspace: string,
) {
  const t = usePosText();
  const [cart, setCart] = useState<PosCart>();
  const [products, setProducts] = useState<PosProduct[]>([]);
  const [after, setAfter] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [order, setOrder] = useState<PosOrder>();
  const [options, setOptions] = useState<{
    payments: { id: string; name: string; mode: string }[];
  }>();
  const [policy, setPolicy] = useState<{ policyVersion: string }>();
  const fence = useRef(false);
  const catalogSequence = useRef(0);
  const current = useRef(cart);
  current.current = cart;
  const storage = `veyndo.pos.${workspace}.${channel.id}`;
  const command = useCallback(
    (operation: string, body: Record<string, unknown> = {}) =>
      request(`/api/pos/${encodeURIComponent(channel.id)}/${operation}`, body),
    [request, channel.id],
  );
  const run = async <T>(task: () => Promise<T>): Promise<T | undefined> => {
    if (fence.current) return;
    fence.current = true;
    setBusy(true);
    setError("");
    try {
      return await task();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      fence.current = false;
      setBusy(false);
    }
  };
  const catalog = useCallback(
    async (query = "", barcode?: string, cursor?: string) => {
      const seq = ++catalogSequence.current;
      try {
        const v = await command("catalog", {
          query,
          ...(current.current ? { cartToken: current.current.token } : {}),
          ...(barcode ? { barcode } : {}),
          ...(cursor ? { after: cursor } : {}),
        });
        if (seq !== catalogSequence.current) return;
        setProducts((old) => (cursor ? [...old, ...v.elements] : v.elements));
        setAfter(v.nextCursor);
        return v.elements as PosProduct[];
      } catch (e) {
        if (seq === catalogSequence.current) setError((e as Error).message);
      }
    },
    [command],
  );
  const next = async () => {
    const v = await command("create");
    setCart(v.cart);
    current.current = v.cart;
    setOrder(undefined);
    setOptions(v.options);
    setPolicy(v.policy);
    sessionStorage.setItem(storage, v.cart.token);
    await catalog();
    return v.cart as PosCart;
  };
  useEffect(() => {
    let active = true;
    void (async () => {
      try {
        const v = await command("context");
        if (!active) return;
        setOptions(v.options);
        setPolicy(v.policy);
        const token = sessionStorage.getItem(storage);
        const restored = token
          ? await command("cart", { cartToken: token }).catch(() => null)
          : null;
        if (!active) return;
        const selected =
          restored?.status === "open"
            ? restored
            : (await command("create")).cart;
        if (!active) return;
        setCart(selected);
        current.current = selected;
        sessionStorage.setItem(storage, selected.token);
        await catalog();
      } catch (e) {
        if (active) setError((e as Error).message);
      }
    })();
    return () => {
      active = false;
      catalogSequence.current++;
    };
  }, [command, storage, catalog]);
  const replace = async (items: ReturnType<typeof sentLine>[]) => {
    const c = current.current;
    if (!c) return;
    const v = await command("replace", {
      cartToken: c.token,
      revision: c.revision,
      items,
    });
    setCart(v);
    current.current = v;
  };
  const add = (p: PosProduct) =>
    run(async () => {
      const lines = cartItems(current.current?.lineItems ?? []);
      const more = lines.some((line) => line.id === p.id && !line.offer)
        ? (p.purchase_steps ?? 1)
        : (p.min_purchase ?? p.minPurchase ?? 1);
      await replace(withProduct(lines, p.id, more));
      return p.name;
    });
  /** Whether a line can be taken out only, because a time is reserved for its quantity. */
  const keeps = (line: PosCart["lineItems"][number]) =>
    keepsQuantity(cart?.lineItems ?? [], line);
  const quantity = (line: PosCart["lineItems"][number], delta: number) =>
    run(() => {
      const next =
        delta < 0 && (keeps(line) || line.quantity <= (line.minPurchase ?? 1))
          ? 0
          : line.quantity + delta * (line.purchaseSteps ?? 1);
      return replace(
        cartItems(
          withQuantity(current.current?.lineItems ?? [], line, next),
        ).map(sentLine),
      );
    });
  /** Puts all lines of a published offer in the sale. The caller says why the shop refused it. */
  const sell = async (lines: OfferCartItemPayload[]) => {
    const c = current.current;
    if (!c || fence.current) throw new Error(t("busy"));
    fence.current = true;
    setBusy(true);
    try {
      const v = await command("replace", {
        cartToken: c.token,
        revision: c.revision,
        add: lines.map(({ referencedId, quantity, offer }) => ({
          id: referencedId,
          quantity,
          offer,
        })),
      });
      setCart(v);
      current.current = v;
    } finally {
      fence.current = false;
      setBusy(false);
    }
  };
  const select = (checkout: PosCart["checkout"]) =>
    run(async () => {
      const c = current.current!;
      const v = await command("select", {
        cartToken: c.token,
        revision: c.revision,
        checkout,
      });
      setCart(v);
      current.current = v;
    });
  const adjust = (
    operation: "currency" | "coupons" | "customer" | "discount",
    value: Record<string, unknown>,
  ) =>
    run(async () => {
      const c = current.current!;
      const v = await command(operation, {
        cartToken: c.token,
        revision: c.revision,
        ...value,
      });
      setCart(v);
      current.current = v;
      if (["currency", "customer"].includes(operation)) {
        const context = await command("context", { cartToken: v.token });
        setOptions(context.options);
        await catalog();
      }
    });
  const complete = (
    tenderMinor: string | undefined,
    terms: boolean,
    digital: boolean,
  ) =>
    run(async () => {
      const c = current.current!;
      if (policy && (c.legal?.strictCheckout || c.legal?.requiresDigital))
        await command("accept", {
          cartToken: c.token,
          policyVersion: policy.policyVersion,
          terms,
          digitalImmediate: digital,
        });
      let v: PosOrder;
      try {
        v = await command("complete", {
          cartToken: c.token,
          revision: c.revision,
          totalMinor: c.price.totalMinor,
          requestKey: `pos-${c.id}`,
          ...(tenderMinor ? { tenderMinor } : {}),
        });
      } catch (e) {
        const status = await command("cart", { cartToken: c.token }).catch(
          () => null,
        );
        if (!status?.order) throw e;
        v = status.order;
      }
      setOrder(v);
      sessionStorage.removeItem(storage);
    });
  const recover = () =>
    run(async () => {
      const v = await command("cart", { cartToken: current.current?.token });
      setCart(v);
      current.current = v;
      if (v.order) setOrder(v.order);
    });
  const resume = (token: string) =>
    run(async () => {
      const v = await command("cart", { cartToken: token });
      if (v.status === "completed") throw new Error(t("closed"));
      setCart(v);
      current.current = v;
      sessionStorage.setItem(storage, token);
      setOrder(undefined);
    });
  return {
    advice: async (message: string) => request("/api/agent/chat", { message }),
    cart,
    products,
    after,
    error,
    busy,
    order,
    options,
    policy,
    command,
    catalog,
    add,
    sell,
    quantity,
    keeps,
    select,
    adjust,
    complete,
    recover,
    refreshPayment: async (reconcile = false) => {
      const v = await command(reconcile ? "reconcile" : "payment", {
        cartToken: current.current?.token,
        ...(reconcile ? { requestKey: crypto.randomUUID() } : {}),
      });
      setOrder({ ...v.order, payment: { ...v.order.payment, ...v.payment } });
      return v.payment;
    },
    /** The channel's paired card readers; `refresh` asks the provider for their current status. */
    readers: async (refresh = false) =>
      (await command("readers", { refresh })).readers as {
        id: string;
        label: string;
        status: string;
      }[],
    pairReader: (registrationCode: string, label: string) =>
      command("reader_register", {
        registrationCode,
        label,
        requestKey: crypto.randomUUID(),
      }),
    /** Presents the sale on a reader (`terminal_collect`) or withdraws it (`terminal_cancel`). */
    terminal: async (
      operation: "terminal_collect" | "terminal_cancel",
      readerId: string,
    ) => {
      const v = await command(operation, {
        cartToken: current.current?.token,
        readerId,
        requestKey: crypto.randomUUID(),
      });
      setOrder({ ...v.order, payment: { ...v.order.payment, ...v.payment } });
      return v.payment;
    },
    resume,
    next: () => run(next),
    hold: () => run(next),
  };
}
