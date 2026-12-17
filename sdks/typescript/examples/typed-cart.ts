/** Compose native MCP calls on a fresh shopper client. Never log the cart credential. */
import type { VeyndoClient } from "../src/index.ts";

export async function quoteItem(client: VeyndoClient, productId: string, quantity: number) {
  const cart = await client.mcp.call("cart.create", {});
  const updated = await client.mcp.call("cart.replace", {
    cartToken: cart.token,
    revision: cart.revision,
    items: [{ id: productId, quantity }],
  });
  if (updated.id !== cart.id || updated.revision <= cart.revision || updated.status !== "open") {
    throw new Error("Unexpected cart after replace. Inspect the cart before continuing.");
  }
  const quote = await client.mcp.call("cart.quote", { cartToken: updated.token });
  if (quote.id !== updated.id || quote.revision !== updated.revision || quote.status !== "open") {
    throw new Error("Cart changed. Review the current quote.");
  }
  const { currency, currencyScale, totalMinor } = quote.price;
  return { currency, currencyScale, totalMinor, revision: quote.revision };
}
