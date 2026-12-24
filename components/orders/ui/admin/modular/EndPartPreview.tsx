/** What ending one part of an order would do, read from the server before anything happens: the parts that go with it, the parts that stay, the money that goes back and what each partner has less then. */
import { useEffect } from "react";
import { Notice, Spinner, Stack } from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { usePartyName } from "./partner-companies";
import { useRecordText } from "./record-i18n";
import { offerRoute, type Offer } from "./record-lists";

export const END_PART = "commerce.parts.end";

type Ending = {
  parts: {
    part: string;
    effect: "withdrawn" | "ended";
    because: string | null;
    amountMinor: number;
  }[];
  /** The parts the order still has. */
  stays: string[];
  /** What each partner has less once the money went back, and what of it was paid out already. */
  partners: { partyId: string; lessMinor: number; owesMinor: number }[];
  /** Money the shop owes back now, and what is taken off an amount nobody has paid. */
  refundMinor: number;
  creditMinor: number;
  currency: string;
  /** Nothing is left of the order afterwards. */
  whole: boolean;
  /** The subscription of the order goes on, and its next period charges every part again. */
  renews: boolean;
  /** Goods the buyer has and has to send back. */
  coming: unknown[];
};

export default function EndPartPreview({
  offer,
  request,
  label,
  onRead,
}: {
  offer: Offer;
  request: RequestFn;
  /** What the buyer read for a part. */
  label: (part: string) => string;
  /** Whether the answer is there, so that the step can be confirmed. */
  onRead: (known: boolean) => void;
}) {
  const { r } = useRecordText();
  const { locale } = useLocale();
  const read = useRead<Ending>(request, offerRoute(offer), {
    body: { ...offer.arguments, preview: true },
  });
  const ending = read.status === "error" ? undefined : read.data;
  const partner = usePartyName(request, !!ending?.partners.length);
  const known = !!ending;
  useEffect(() => onRead(known), [known, onRead]);
  if (read.status === "error") {
    const { diagnostic = "", message } = read.error as Error & {
      diagnostic?: string;
    };
    return (
      <Notice tone="danger" title={r("notEnded")}>
        {diagnostic === "returnFirst"
          ? r("partIsOut")
          : diagnostic.startsWith("The payment of this order is still open")
            ? r("endUnpaid")
            : message}
      </Notice>
    );
  }
  if (!ending) return <Spinner label={r("readingEnd")} />;
  const money = (minor: number) =>
    formatMinorUnits(minor, ending.currency, locale);
  return (
    <Stack gap="3">
      <ul>
        {ending.parts.map(({ part, effect, because, amountMinor }) => (
          <li key={part}>
            {r(effect === "withdrawn" ? "partGoes" : "partStops", {
              part: label(part),
              amount: money(amountMinor),
            })}
            {because && ` ${r("partBecause", { part: label(because) })}`}
          </li>
        ))}
      </ul>
      {ending.stays.length > 0 && (
        <p>{r("endStays", { parts: ending.stays.map(label).join(", ") })}</p>
      )}
      <p>
        <strong>
          {ending.refundMinor > 0
            ? r("endRefund", { amount: money(ending.refundMinor) })
            : r("endNoRefund")}
        </strong>
        {ending.creditMinor > 0 &&
          ` ${r("endCredit", { amount: money(ending.creditMinor) })}`}
      </p>
      {ending.partners.map(({ partyId, lessMinor, owesMinor }) => (
        <p key={partyId}>
          {r(owesMinor > 0 ? "endPartnerOwes" : "endPartnerLess", {
            partner: partner(partyId),
            amount: money(owesMinor || lessMinor),
          })}
        </p>
      ))}
      {ending.coming.length > 0 && <p>{r("endComing")}</p>}
      {ending.renews && <Notice tone="warning">{r("endRenews")}</Notice>}
      {ending.whole && <Notice tone="warning">{r("endWhole")}</Notice>}
    </Stack>
  );
}
