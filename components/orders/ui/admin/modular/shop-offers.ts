/** The offers a shop sells as Studio reads them, with the languages their names are written in. */
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { MissingForSale } from "./NotForSale";
import type { TextMap } from "../../../../../frontend/src/shared/geography/geography-types";

/** What becomes of access when the whole price is paid back and the order goes on. */
export type AfterFullRefund = "stays" | "ends";
export type AccessTerms = {
  days: number | null;
  maxUses: number | null;
  /** The server always says which of the two holds. */
  afterFullRefund: AfterFullRefund;
};
export type OfferLine = {
  lineId: string;
  commitment: string;
  resourceType: string;
  /** The product that prices the line; none while the buyer chooses it or nobody has named one. */
  product: string | null;
  /** What the catalogue calls that product in the language of Studio. */
  productName?: string | null;
  /** For the price of a time: whether customers can also buy the product without one. */
  soldAlone?: boolean | null;
  accessTerms: AccessTerms;
};
export type ShopOffer = {
  id: string;
  modelId: string;
  /** What buyers read, in the language of Studio; none while the offer goes by the name of its model. */
  name: string | null;
  description: string | null;
  translations: TextMap;
  composition: boolean;
  /** `replaced`: the settings sell another version of this composition. */
  state: "on_sale" | "replaced" | "withdrawn";
  version: number;
  currency: string | null;
  unitMinor: number | null;
  lines: OfferLine[];
  versions: { version: number; model: string; onSale: boolean }[];
  /** Whether customers can buy it now; a server of the release before does not say so. */
  buyable?: boolean;
  /** What it lacks for that, line by line. */
  missing?: MissingForSale[];
};
export type ShopOffers = {
  offers: ShopOffer[];
  mainLocale: string;
  locales: string[];
};

/** Reads the offers; a new `version` reads them again, and nothing is read without the right to. */
export const useShopOffers = (
  request: RequestFn,
  version?: number,
  enabled = true,
) =>
  useRead<ShopOffers>(request, "/api/merchant/commerce/offers", {
    version,
    enabled,
  });

/** The texts as the server takes them: an offer has no empty name, so an emptied one is the name of the main language again. A description may be empty. */
const written = (texts: TextMap): TextMap =>
  Object.fromEntries(
    Object.entries(texts).map(([language, text]) => [
      language,
      {
        name: text.name?.trim() ? text.name : null,
        description: text.description ?? null,
      },
    ]),
  );

/** The languages somebody wrote a text in, for an offer that has none yet. */
export const newTexts = (texts: TextMap): TextMap => changedTexts({}, texts);

/** The languages in which the texts differ from before; one without any text goes back to the main language. */
export function changedTexts(before: TextMap, after: TextMap): TextMap {
  const had = written(before);
  return Object.fromEntries(
    Object.entries(written(after)).filter(
      ([language, { name, description }]) =>
        name !== (had[language]?.name ?? null) ||
        description !== (had[language]?.description ?? null),
    ),
  );
}
