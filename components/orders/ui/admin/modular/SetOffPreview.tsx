/** What a payout with a set-off would do, read from the server before anything is written: the full share, what is deducted for which orders and what leaves the shop. */
import { useEffect } from "react";
import { Notice, Spinner, Stack } from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useRecordText } from "./record-i18n";
import { offerRoute, type Offer } from "./record-lists";

type Payout = {
  currency: string;
  shareMinor: number;
  setOffMinor: number;
  releasedMinor: number;
  /** What each order gets of the set-off and what the partner owes for it afterwards. */
  setOff: {
    orderId: string;
    orderNumber: string | null;
    amountMinor: number;
    owedMinor: number;
  }[];
};

/** Whether a step deducts something, so that both amounts have to be read before it is confirmed. */
export const setsOff = (offer: Offer) =>
  Number(offer.arguments.setOffMinor ?? 0) > 0;

export default function SetOffPreview({
  offer,
  request,
  onRead,
}: {
  offer: Offer;
  request: RequestFn;
  /** Whether the answer is there, so that the step can be confirmed. */
  onRead: (known: boolean) => void;
}) {
  const { r } = useRecordText();
  const { locale } = useLocale();
  const read = useRead<Payout>(request, offerRoute(offer), {
    body: { ...offer.arguments, preview: true },
  });
  const payout = read.status === "error" ? undefined : read.data;
  const known = !!payout;
  useEffect(() => onRead(known), [known, onRead]);
  if (read.status === "error")
    return (
      <Notice tone="danger" title={r("failed")}>
        {read.error instanceof Error ? read.error.message : String(read.error)}
      </Notice>
    );
  if (!payout) return <Spinner label={r("readingPayout")} />;
  const money = (minor: number) =>
    formatMinorUnits(minor, payout.currency, locale);
  return (
    <Stack gap="3">
      <p>{r("setOffShare", { amount: money(payout.shareMinor) })}</p>
      <ul>
        {payout.setOff.map((one) => (
          <li key={one.orderId}>
            {r(one.owedMinor > 0 ? "setOffPart" : "setOffAll", {
              amount: money(one.amountMinor),
              order: one.orderNumber ?? one.orderId,
              left: money(one.owedMinor),
            })}
          </li>
        ))}
      </ul>
      <p>
        <strong>
          {payout.releasedMinor > 0
            ? r("setOffLeaves", { amount: money(payout.releasedMinor) })
            : r("setOffNothing")}
        </strong>
      </p>
    </Stack>
  );
}
