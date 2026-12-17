/** Offline wire test for the generated SDK and the typed cart example. No live server or credentials. */
import { VeyndoClient, VeyndoError } from "../src/index.ts";
import { quoteItem } from "../examples/typed-cart.ts";

type Scenario = "ok" | "stale" | "other" | "conflict" | "uncertain";
for (const scenario of ["ok", "stale", "other", "conflict", "uncertain"] as Scenario[]) {
  const calls: string[] = [];
  const client = new VeyndoClient({
    baseUrl: "https://shop.invalid", tenant: "synthetic",
    fetch: async (url, init) => {
      if (String(url) !== "https://shop.invalid/mcp" || new Headers(init?.headers).get("x-tenant") !== "synthetic") {
        throw new Error("Wrong scope");
      }
      const { id, params: { name, arguments: args } } = JSON.parse(String(init?.body));
      calls.push(name);
      const reply = (structuredContent: unknown, isError = false) =>
        Response.json({ jsonrpc: "2.0", id, result: { structuredContent, isError } });
      const base = { id: "c", status: "open", price: { currency: "EUR", currencyScale: 2, totalMinor: "0" } };
      if (name === "cart.create") return reply({ ...base, token: "first", revision: 7 });
      if (name === "cart.replace") {
        if (args.cartToken !== "first" || args.revision !== 7 || args.items[0].id !== "lamp" || args.items[0].quantity !== 2) {
          throw new Error("Lost input binding");
        }
        if (scenario === "conflict" || scenario === "uncertain") {
          const conflict = scenario === "conflict";
          return reply({ errors: [{ status: conflict ? 409 : 502, retryable: false, kind: conflict ? "conflict" : "output_contract_error" }] }, true);
        }
        return reply({ ...base, revision: 8, token: "second" });
      }
      if (name !== "cart.quote" || args.cartToken !== "second") throw new Error("Wrong cart credential");
      return reply({ ...base, id: scenario === "other" ? "another" : "c", revision: scenario === "stale" ? 9 : 8,
        price: { ...base.price, totalMinor: "9007199254740993" } });
    },
  });
  let failure: unknown;
  const quote = await quoteItem(client, "lamp", 2).catch((e: unknown) => { failure = e; });
  const sequence = "cart.create,cart.replace";
  if (scenario === "conflict" || scenario === "uncertain") {
    if (calls.join() !== sequence || !(failure instanceof VeyndoError) ||
        failure.kind !== (scenario === "conflict" ? "conflict" : "output_contract_error")) throw new Error(scenario);
  } else {
    if (calls.join() !== sequence + ",cart.quote") throw new Error("Unexpected calls");
    if (scenario === "ok") {
      if (!quote || quote.totalMinor !== "9007199254740993" || quote.revision !== 8 || "token" in quote) throw new Error("Incorrect quote");
    } else if (!(failure instanceof Error) || !failure.message.startsWith("Cart changed.")) throw new Error(scenario);
  }
}
console.log("PASS typed cart, exact amount, changed revision, wrong cart, conflict and uncertain write");
