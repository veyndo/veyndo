/** The records a figure was counted from: each customer with the order or refusal, the hand-over, the return, the bills and what was late. */
import { useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Notice,
  Stack,
  type Tone,
} from "../../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useYearFormat, type Money } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import type { Booking, Evidence } from "./year-types";

const tones: Record<string, Tone> = {
  ordered: "positive",
  refused: "warning",
  left: "neutral",
};

export default function YearEvidence({
  request,
  year,
  figure,
  unit,
  onClose,
}: {
  request: RequestFn;
  year: string;
  figure: string;
  /** What the meter of the offer counts. */
  unit: string;
  onClose: () => void;
}) {
  const t = useYearText();
  const word = useYearName();
  const [after, setAfter] = useState(0);
  const [pages, setPages] = useState<Record<number, Booking[]>>({});
  const read = useRead<Evidence>(
    request,
    `/api/agent/scenario-years/${encodeURIComponent(year)}/evidence?figure=${encodeURIComponent(figure)}&after=${after}`,
  );
  const page = read.data;
  // Every page that was opened stays on screen.
  useEffect(() => {
    if (page) setPages((known) => ({ ...known, [after]: page.bookings }));
  }, [page, after]);
  const bookings = Object.values(pages).flat();
  return (
    <Card
      title={t("behind", { figure: word(figure, "figure_") })}
      level={4}
      actions={<Button onClick={onClose}>{t("close")}</Button>}
    >
      {!!read.error && (
        <Notice tone="danger">{(read.error as Error).message}</Notice>
      )}
      {page && !page.total && <p>{t("nothing")}</p>}
      <ol>
        {bookings.map((booking) => (
          <Line
            key={booking.arrival.number}
            booking={booking}
            money={page ?? { currency: "EUR", scale: 2 }}
            unit={unit}
          />
        ))}
      </ol>
      {!page && !read.error && <p>{t("loading")}</p>}
      {page?.next != null && (
        <Button onClick={() => setAfter(page.next!)}>{t("more")}</Button>
      )}
    </Card>
  );
}

function Line({
  booking,
  money,
  unit,
}: {
  booking: Booking;
  money: Money;
  unit: string;
}) {
  const t = useYearText();
  const { amount, day, number } = useYearFormat();
  const { arrival, outcome, order, refusal } = booking;
  const facts = [
    order &&
      t("order", {
        id: order.id.slice(0, 8),
        amount: amount(money, order.totalMinor),
      }),
    booking.paidAt !== null && t("paid", { date: day(booking.paidAt) }),
    booking.handedOverAt !== null &&
      t("handedOver", { date: day(booking.handedOverAt) }),
    booking.returnedAt !== null &&
      t("returned", {
        due: day(booking.dueAt ?? arrival.endsAt),
        date: day(booking.returnedAt),
      }),
  ].filter(Boolean);
  const late = booking.obligations.filter((duty) => duty.overdueAt !== null);
  return (
    <li value={arrival.number}>
      <Stack direction="row" align="center" gap="2" wrap>
        <strong>
          {t("booking", {
            number: arrival.number,
            customer: arrival.customer,
          })}
        </strong>
        {outcome && (
          <Badge tone={tones[outcome]}>{t(`outcome_${outcome}`)}</Badge>
        )}
      </Stack>
      <p>
        {day(arrival.at)} ·{" "}
        {t("window", { from: day(arrival.startsAt), to: day(arrival.endsAt) })}
      </p>
      {refusal && (
        <p>
          {t("answered", { detail: refusal.detail, status: refusal.status })}
        </p>
      )}
      {!!facts.length && <p>{facts.join(" · ")}</p>}
      {booking.missing && <p>{t("missingThen")}</p>}
      {late.map((duty) => (
        <p key={duty.node}>
          {t("overdue", { date: day(duty.overdueAt!) })} (
          <code>{duty.node}</code>)
        </p>
      ))}
      {!!booking.bills.length && (
        <ul aria-label={t("figure_bills")}>
          {booking.bills.map((bill) => (
            <li key={bill.period}>
              {t("bill", {
                period: bill.period,
                units: number(bill.units),
                unit,
                amount: amount(money, bill.totalMinor),
              })}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
