/** The account page of the published business: the person's orders and care first, then the rentals, booked times, access, usage and contracts the shop's offers left them with, in the page document the shop designed. */
import type { ReactNode } from "react";
import CommerceLayout from "../../../../../extensions/apps/site-builder/storefront/CommerceLayout";
import {
  RecordReader,
  useBuyerCommerce,
  useOfferModels,
} from "../../../../../frontend/src/shared/commerce/offer-session";
import {
  promises,
  promisesKept,
  surfaceParts,
} from "../../../../../frontend/src/shared/commerce/surfaces";

/** The sections a portal starts with: what the published offers promise and what the reader already has. */
export function useRecordParts(surface: "account" | "company") {
  const { models = [] } = useOfferModels();
  const { data } = useBuyerCommerce();
  return surfaceParts(surface, [...promises(models), ...promisesKept(data)]);
}

function Sections({ overview }: { overview: ReactNode }) {
  return (
    <CommerceLayout
      kind="account"
      sections={{ overview }}
      parts={useRecordParts("account")}
    />
  );
}

export default function AccountCommerce({
  overview,
  onOrder,
  onAdded,
}: {
  overview: ReactNode;
  onOrder: (id: string) => void;
  onAdded: () => void;
}) {
  return (
    <RecordReader openOrder={onOrder} onAdded={onAdded}>
      <Sections overview={overview} />
    </RecordReader>
  );
}
