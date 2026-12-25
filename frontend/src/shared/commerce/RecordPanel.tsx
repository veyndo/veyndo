/** What the shop keeps for the reader after the purchase: rentals with returns and deposits, booked times, contracts and, for a partner company, its payouts and the times it is needed at. Account, portals and placed site sections render exactly this. */
import {
  periodText,
  recordKindText,
  recordList,
  storefrontText,
  type RecordListKind,
  type RecordListRow,
} from "../../kit/storefront";
import { minorUnitDigits } from "../../kit/api";
import {
  useBuyerCommerce,
  useOfferModels,
  useOfferShop,
  type BuyerCommerce,
  type RecordModel,
} from "./offer-session";
import type { ModelSummary } from "./offer-model";
import { businessModelName } from "../i18n/business-model-names";

/** An amount of a record in the currency's main unit; without a currency there is nothing to show. */
const amountOf = (
  kind: NonNullable<RecordListRow["amounts"]>[number]["kind"],
  minor: number,
  currency: string | null,
  scale: number | null,
): NonNullable<RecordListRow["amounts"]> =>
  currency && minor > 0
    ? [
        {
          kind,
          currency,
          amount: minor / 10 ** (scale ?? minorUnitDigits(currency)),
        },
      ]
    : [];

/** The rows of one kind as the part shows them. The time of the shop decides whether a rented thing is overdue. */
export function recordRows(
  kind: RecordListKind,
  data: BuyerCommerce,
  models: ModelSummary[],
  locale: string,
  now = data.now ?? Date.now() / 1000,
): RecordListRow[] {
  /** The offer a record belongs to, as the shop called it when it was sold. */
  const offer = (model: RecordModel) =>
    model
      ? model.title ||
        models.find((m) => m.id === model.id)?.title ||
        businessModelName(model.id, locale) ||
        model.id
      : undefined;
  const order = (id: string) => ({
    orderId: id,
    orderNumber: data.orderNumbers[id] ?? undefined,
  });
  switch (kind) {
    case "rentals":
      return data.rentals.map((r) => {
        const out = r.state === "handed_over";
        return {
          id: r.id,
          title: r.title || r.resourceKey,
          state: r.state as RecordListRow["state"],
          late: out && r.dueAt !== null && r.dueAt < now,
          startsAt: out ? undefined : (r.startsAt ?? undefined),
          endsAt: r.dueAt ?? undefined,
          model: offer(r.model),
          amounts: [
            ...amountOf("deposit", r.depositMinor, r.currency, r.currencyScale),
            ...amountOf(
              "kept",
              r.depositCapturedMinor,
              r.currency,
              r.currencyScale,
            ),
          ],
          ...order(r.orderId),
        };
      });
    case "bookings":
      return data.reservations.map((b) => ({
        id: b.id,
        title: b.title || b.resourceKey,
        state: b.state as RecordListRow["state"],
        startsAt: b.startsAt,
        endsAt: b.endsAt,
        count: b.quantity,
        model: offer(b.model),
        ...order(b.orderId),
      }));
    case "agreements":
      return data.agreements.map((a) => ({
        id: a.id,
        title: offer(a.model) ?? data.orderNumbers[a.orderId] ?? a.id,
        state: a.status as RecordListRow["state"],
        since: a.createdAt,
        open: a.openObligations,
        ...order(a.orderId),
      }));
    case "appointments":
      return (data.appointments ?? []).map((one) => {
        const work = one.work.join(", ");
        return {
          id: one.id,
          title: work || one.offer || one.resourceKey,
          state: "committed",
          startsAt: one.startsAt,
          endsAt: one.endsAt,
          count: one.quantity,
          model: work ? one.offer : undefined,
          orderNumber: one.orderNumber || undefined,
        };
      });
    case "payouts":
      return (data.shares ?? []).flatMap((s, index, all) => {
        const { state, currency, currencyScale: scale } = s;
        // The share the shop keeps is no payout.
        if (state === "own") return [];
        return {
          id: `${s.orderNumber}:${s.role}:${index}`,
          title: [
            offer(s.model) ?? s.orderNumber,
            s.periodKey && periodText(locale, s.periodKey),
          ]
            .filter(Boolean)
            .join(", "),
          state,
          since: s.orderedAt,
          // Who has one share of an order knows what it is for.
          role: all.some(
            (one) =>
              one !== s &&
              one.orderNumber === s.orderNumber &&
              one.role !== s.role,
          )
            ? s.role
            : undefined,
          orderNumber: s.orderNumber || undefined,
          amounts: [
            ...amountOf("share", s.shareMinor, currency, scale),
            ...amountOf("refunded", s.refundedMinor, currency, scale),
            ...amountOf("owed_back", s.owedBackMinor ?? 0, currency, scale),
            ...amountOf("paid_back", s.repaidMinor ?? 0, currency, scale),
            ...amountOf("set_off", s.setOffMinor ?? 0, currency, scale),
          ],
        };
      });
  }
}

const source = {
  rentals: "rentals",
  bookings: "reservations",
  agreements: "agreements",
  payouts: "shares",
  appointments: "appointments",
} as const satisfies Record<RecordListKind, string>;

/** One list of the reader's records with its loading, empty and withheld states. */
export function RecordPanel({
  kind,
  locale,
  heading,
}: {
  kind: RecordListKind;
  locale: string;
  heading?: string;
}) {
  const t = storefrontText(locale);
  const { openOrder, company } = useOfferShop();
  const { buyer, data, loading, error } = useBuyerCommerce();
  const { models = [] } = useOfferModels();
  const parsed =
    data &&
    recordList.parse({
      locale,
      kind,
      heading,
      records: recordRows(kind, data, models, locale),
      more: data.more.includes(source[kind]) || undefined,
    });
  if (parsed?.ok && parsed.props.records.length) {
    const Part = recordList.Component;
    return (
      <Part
        {...parsed.props}
        onOpen={
          openOrder &&
          ((detail) => detail.kind === "order" && openOrder(detail.id))
        }
      />
    );
  }
  const title = heading ?? recordKindText(t, kind);
  return (
    <section
      className="vy-sf-entitlements"
      aria-label={title}
      data-records={kind}
    >
      <div className="vy-sf-entitlements-head">
        <h3>{title}</h3>
      </div>
      <p role="status">
        {t(
          loading
            ? "loading"
            : buyer === "preview"
              ? "recordsPreview"
              : error || (parsed && !parsed.ok)
                ? "liveDataFailed"
                : buyer === "guest"
                  ? "recordsSignIn"
                  : kind === "payouts" && (!company || !data?.shares)
                    ? "recordsNoPayouts"
                    : kind !== "appointments"
                      ? "recordsEmpty"
                      : company && data?.appointments
                        ? "recordsNoAppointments"
                        : "recordsNoPartner",
        )}
      </p>
    </section>
  );
}
