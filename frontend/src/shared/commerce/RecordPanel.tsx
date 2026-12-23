/** What the shop keeps for the reader after the purchase: rentals with returns and deposits, booked times, contracts and, for a partner company, its payouts. Account, portals and placed site sections render exactly this. */
import {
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

const inLanguage = (
  labels: Record<string, string> | undefined,
  locale: string,
) => labels?.[locale] ?? labels?.[locale.split("-")[0]] ?? labels?.en;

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
  const version = (model: RecordModel) =>
    model
      ? `${model.title || models.find((m) => m.id === model.id)?.title || model.id} ${model.version}`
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
          title: r.resourceKey,
          state: r.state as RecordListRow["state"],
          late: out && r.dueAt !== null && r.dueAt < now,
          startsAt: out ? undefined : (r.startsAt ?? undefined),
          endsAt: r.dueAt ?? undefined,
          model: version(r.model),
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
        title: b.resourceKey,
        state: b.state as RecordListRow["state"],
        startsAt: b.startsAt,
        endsAt: b.endsAt,
        count: b.quantity,
        model: version(b.model),
        ...order(b.orderId),
      }));
    case "agreements":
      return data.agreements.map((a) => ({
        id: a.id,
        title: version(a.model) ?? data.orderNumbers[a.orderId] ?? a.id,
        state: a.status as RecordListRow["state"],
        since: a.createdAt,
        open: a.openObligations,
        ...order(a.orderId),
      }));
    case "payouts":
      return (data.shares ?? []).map((s, index) => ({
        id: `${s.orderNumber}:${s.role}:${index}`,
        title: [version(s.model) ?? s.orderNumber, s.periodKey]
          .filter(Boolean)
          .join(", "),
        // A share the refunds used up has nothing left to pay out.
        state: s.released
          ? "released"
          : s.refundedMinor >= s.shareMinor && s.shareMinor > 0
            ? "refunded"
            : "open",
        since: s.orderedAt,
        role: s.role,
        orderNumber: s.orderNumber || undefined,
        orderState: s.orderState
          ? (inLanguage(data.orderStateLabels[s.orderState], locale) ??
            s.orderState)
          : undefined,
        amounts: [
          ...amountOf("share", s.shareMinor, s.currency, s.currencyScale),
          ...amountOf("refunded", s.refundedMinor, s.currency, s.currencyScale),
        ],
      }));
  }
}

const source = {
  rentals: "rentals",
  bookings: "reservations",
  agreements: "agreements",
  payouts: "shares",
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
                    : "recordsEmpty",
        )}
      </p>
    </section>
  );
}
