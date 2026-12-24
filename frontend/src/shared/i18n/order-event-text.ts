/** What happened to an order, in the reader's language: written texts, issued documents and the states it reached. */
import { contentText, type LocalizedText } from "./content-language";
import { useOperationsText } from "./operations-i18n";
import { usePatternText } from "./pattern-i18n";
import { useShipmentText } from "./shipment-i18n";

export type OrderEvent = {
  kind: string;
  /** What the kind records: a text, a document with its number, or the state of the order, a payment or a delivery. */
  data: {
    text?: string;
    event?: string;
    kind?: string;
    number?: string;
    state?: string;
    /** The pieces that come or came back, and those the stock has again once somebody decided that. */
    coming?: Pieces[];
    restocked?: Pieces[] | null;
  };
};
type Pieces = { quantity: number };
const count = (pieces: Pieces[]) =>
  pieces.reduce((sum, part) => sum + part.quantity, 0);
/** The states of the order as the merchant named them. */
export type OrderStates = {
  states?: { id: string; label?: LocalizedText }[];
  mainLocale?: string;
};

export function useOrderEventText() {
  const { o, locale } = useOperationsText();
  const { eventName } = usePatternText();
  const shipmentText = useShipmentText();
  return ({ kind, data }: OrderEvent, workflow: OrderStates = {}) => {
    switch (kind) {
      case "note":
      case "flow":
        return data.text ?? data.event ?? o(kind);
      case "delivery.split":
        return shipmentText("splitEvent");
      case "historical_import":
        return eventName("order.imported_as_history");
      case "receipt":
        return `${o(data.kind ?? kind)} ${data.number ?? ""}`.trim();
    }
    if (!data.state) return o(kind);
    if (kind === "return" && data.state === "received" && data.coming?.length)
      return [
        `${o("piecesBack")}: ${count(data.coming)}`,
        ...(data.restocked
          ? [`${o("piecesInStock")}: ${count(data.restocked)}`]
          : []),
      ].join(" · ");
    const named = workflow.states?.find((state) => state.id === data.state);
    const state =
      contentText(named?.label ?? {}, locale, workflow.mainLocale ?? "en-GB") ||
      o(data.state);
    return `${o(data.kind ?? kind)} → ${state}`;
  };
}
