/** Runs the actions a published offer declares for buyers through the shop's typed operations and reports only what the server confirmed. */
import { useState } from "react";
import {
  createHeadlessEisBridge,
  formatMinorUnits,
  type HeadlessActionSpace,
  type HeadlessOperationReceipt,
} from "../../kit/api";
import type { RequestFn } from "../api/types";
import type { ModelSummary } from "./offer-model";
import { useOfferShop } from "./offer-session";

/** The verbs `/store-api/commerce/eis/execute` admits for buyers; every other operation belongs to the merchant. */
const buyerVerbs: ReadonlySet<string> = new Set([
  "discover_offers",
  "inspect_action_space",
  "read_ledger_statement",
  "reserve_allocation",
  "request_quote",
  "commit_agreement",
  "submit_attestation",
]);
/** The buyer verb of an operation such as `commerce.eis.request_quote`, if buyers may run it. */
export function buyerVerb(operation: string): string | undefined {
  const verb = operation.replace(/^(commerce\.)?eis\./, "");
  return buyerVerbs.has(verb) ? verb : undefined;
}

/** What the shop admits as the request for a quote of one offer, if this shopper may ask for one. */
function quoteOf(space: HeadlessActionSpace, modelId: string) {
  return [...space.actions, ...space.blockedActions].find(
    (entry) =>
      entry.verb === "request_quote" &&
      entry.actionId.startsWith("request_quote:") &&
      entry.modelLockId?.startsWith(`${modelId}@`),
  );
}
/** Whether the shop makes this shopper a quote of the offer. */
export async function quotable(request: RequestFn, modelId: string) {
  const bridge = createHeadlessEisBridge(request, "/store-api/commerce/eis");
  return !!quoteOf(await bridge.inspectActionSpace(), modelId)?.executable;
}

type Quote = {
  id: string;
  currency: string;
  totalMinor: number;
  /** Took the place of one the shop refused. */
  renewed?: boolean;
};
export type ActionOutcome =
  | { kind: "done"; receipt: HeadlessOperationReceipt; total?: string }
  /** A binding step first shows the price the server computed; repeating the action accepts it. */
  | { kind: "quoted"; total: string }
  | { kind: "refused"; reason: string }
  | { kind: "unavailable" };

/** Executes a buyer action of `model`; the server checks permission, terms and price again. */
export function useBuyerActions(
  model: ModelSummary | undefined,
  locale: string,
) {
  const { request } = useOfferShop();
  const [quotes, setQuotes] = useState<ReadonlyMap<string, Quote>>(new Map());
  const bridge = createHeadlessEisBridge(request, "/store-api/commerce/eis");
  const total = (quote: Quote) =>
    formatMinorUnits(quote.totalMinor, quote.currency, locale);

  const run = async (
    operation: string,
    held: Quote | undefined,
  ): Promise<ActionOutcome> => {
    const wanted = buyerVerb(operation);
    if (!wanted || !model) return { kind: "unavailable" };
    const hold = (quote?: Quote) =>
      setQuotes((before) => {
        const next = new Map(before);
        if (quote) next.set(model.id, quote);
        else next.delete(model.id);
        return next;
      });
    const accepted = wanted === "commit_agreement" ? held : undefined;
    const verb =
      wanted === "commit_agreement" && !accepted ? "request_quote" : wanted;
    try {
      const space = await bridge.inspectActionSpace();
      const entry =
        verb === "request_quote"
          ? quoteOf(space, model.id)
          : [...space.actions, ...space.blockedActions].find(
              (e) => e.verb === verb,
            );
      if (!entry) return { kind: "unavailable" };
      if (!entry.executable)
        return { kind: "refused", reason: entry.denialReason ?? "" };
      const receipt = await bridge.executeVerb(
        verb,
        accepted ? { quoteId: accepted.id } : entry.defaults,
        // Accepting the same quote twice is one agreement.
        accepted ? { idempotencyKey: `accept:${accepted.id}` } : undefined,
      );
      const quote = receipt.result?.quote as Quote | undefined;
      if (accepted) hold();
      else if (quote?.id) hold(quote);
      if (verb !== wanted)
        return quote?.id
          ? { kind: "quoted", total: total(quote) }
          : { kind: "refused", reason: receipt.externalStatus ?? "" };
      return {
        kind: "done",
        receipt,
        total: quote?.id ? total(quote) : undefined,
      };
    } catch (error) {
      const status = (error as { status?: number }).status;
      if (accepted && (status === 409 || status === 404)) {
        // Whether a quote still holds is the server's answer: a shop can live on a clock of its own. A quote that ran out,
        // or that was made for the visitor before the sign-in, is asked for again once; a second refusal has another
        // reason, and the buyer reads it. After any other failure the quote stays: accepting it twice is one agreement.
        hold();
        if (!accepted.renewed) {
          const again = await run(operation, undefined);
          if (again.kind === "quoted")
            setQuotes((before) => {
              const quote = before.get(model.id);
              return quote
                ? new Map(before).set(model.id, { ...quote, renewed: true })
                : before;
            });
          return again;
        }
      }
      return {
        kind: "refused",
        reason: error instanceof Error ? error.message : String(error),
      };
    }
  };
  return (operation: string) => run(operation, model && quotes.get(model.id));
}
