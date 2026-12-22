/** Runs the actions a published offer declares for buyers through the shop's typed operations and reports only what the server confirmed. */
import { useState } from "react";
import {
  createHeadlessEisBridge,
  formatMinorUnits,
  type HeadlessOperationReceipt,
} from "../../kit/api";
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

type Quote = {
  id: string;
  currency: string;
  totalMinor: number;
  expiresAtEpochSecs: number;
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

  return async (operation: string): Promise<ActionOutcome> => {
    const wanted = buyerVerb(operation);
    if (!wanted || !model) return { kind: "unavailable" };
    const held = quotes.get(model.id);
    const accepted =
      wanted === "commit_agreement" &&
      held &&
      held.expiresAtEpochSecs * 1000 > Date.now()
        ? held
        : undefined;
    const verb =
      wanted === "commit_agreement" && !accepted ? "request_quote" : wanted;
    try {
      const space = await bridge.inspectActionSpace();
      const entry = [...space.actions, ...space.blockedActions].find(
        (e) =>
          e.verb === verb &&
          (verb === "request_quote"
            ? e.actionId.startsWith("request_quote:") &&
              e.modelLockId?.startsWith(`${model.id}@`)
            : true),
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
      setQuotes((before) => {
        const next = new Map(before);
        if (accepted) next.delete(model.id);
        else if (quote?.id) next.set(model.id, quote);
        return next;
      });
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
      return {
        kind: "refused",
        reason: error instanceof Error ? error.message : String(error),
      };
    }
  };
}
