/** What keeps customers from buying an offer, as the server says it: a product that sets a price, or a place that can be booked. */
import { useModularText } from "./modular-i18n";
import { useOfferText } from "./offer-i18n";
import { usePromiseText } from "./promise-i18n";

/** A line of an offer and what it lacks; nothing is named where the offer states no product. */
export type MissingForSale = {
  lineId: string;
  lacks: "product" | "place";
  named: string | null;
};

type Line = {
  lineId: string;
  commitment: string;
  resourceType?: string | null;
};

export default function NotForSale({
  missing,
  lines,
  own = true,
}: {
  missing: MissingForSale[];
  lines: Line[];
  /** The shop put this offer together itself; a built-in model names products nobody chose. */
  own?: boolean;
}) {
  const { o } = useOfferText();
  const { m } = useModularText();
  const { lineName } = usePromiseText();
  const said = missing.flatMap(({ lineId, lacks, named }) => {
    const line = lines.find((one) => one.lineId === lineId);
    if (!line) return [];
    const name = lineName(line, lines);
    if (lacks === "place")
      return o("lacksPlace", {
        name: named ?? "",
        list: m("machines"),
      });
    if (!named)
      return line.resourceType === "catalog_product"
        ? o("lacksGoods")
        : o("lacksPrice", { line: name });
    return own
      ? o("lacksProduct", { product: named, line: name })
      : o("lacksPrice", { line: name });
  });
  return (
    <div className="model-lacks">
      <p>{o("notForSale")}</p>
      <ul>
        {[...new Set(said)].map((one) => (
          <li key={one}>{one}</li>
        ))}
      </ul>
      {!own && <p>{o("notForSaleModel", { heading: m("composeTitle") })}</p>}
    </div>
  );
}
