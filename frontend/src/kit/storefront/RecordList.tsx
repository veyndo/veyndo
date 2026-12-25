/** Record list part: what the shop keeps for the reader after the purchase — rentals, booked times, contracts and, for a partner, payouts and the times he is needed at — with their state, time and amounts. */
import { useState } from "react";
import { z } from "zod";
import { Button } from "../ui";
import { amount, currency, definePart, locale } from "./contract";
import {
  dateText,
  momentText,
  money,
  recordAmountText,
  recordKindText,
  recordRoleText,
  recordStateText,
  recordStates,
  storefrontText,
  windowText,
} from "./storefront-i18n";

export const recordKind = z.enum([
  "rentals",
  "bookings",
  "agreements",
  "payouts",
  "appointments",
]);
export type RecordListKind = z.infer<typeof recordKind>;
/** Rows shown before the reader asks for the others. */
const FIRST = 5;

const moment = z.number().int().min(0).max(9_999_999_999);
const record = z.object({
  id: z.string().min(1).max(200),
  title: z.string().min(1).max(300),
  state: z.enum(recordStates),
  /** A rented thing that is still out after its time. */
  late: z.boolean().optional(),
  startsAt: moment.optional(),
  /** The end of a booked time, or when a rented thing is due back. */
  endsAt: moment.optional(),
  /** When a contract or share began. */
  since: moment.optional(),
  count: z.number().int().min(1).optional(),
  /** Promises of a contract that are not kept yet. */
  open: z.number().int().min(0).optional(),
  /** The part a partner plays in an order. */
  role: z.string().max(60).optional(),
  orderNumber: z.string().max(100).optional(),
  /** What the shop calls the state of the order. */
  orderState: z.string().max(100).optional(),
  /** The order to open, where the reader may open it. */
  orderId: z.string().min(1).max(200).optional(),
  /** The offer the record belongs to, by the name the shop sold it under. */
  model: z.string().max(300).optional(),
  amounts: z
    .array(
      z.object({
        kind: z.enum([
          "deposit",
          "kept",
          "share",
          "refunded",
          "owed_back",
          "paid_back",
          "set_off",
          "total",
        ]),
        amount,
        currency,
      }),
    )
    .max(5)
    .default([]),
});
export type RecordListRow = z.input<typeof record>;

export const recordList = definePart({
  id: "record-list",
  version: 1,
  schema: z.object({
    locale,
    kind: recordKind,
    heading: z.string().min(1).max(200).optional(),
    records: z.array(record).max(100),
    /** The shop has older records than these. */
    more: z.boolean().optional(),
  }),
  config: z.object({
    /** Which records the section shows. */
    recordKind: recordKind.default("rentals"),
    /** A heading above the list; without one the records name themselves. */
    heading: z.string().min(1).max(200).optional(),
  }),
  Component: function RecordList({
    locale: language,
    kind,
    heading,
    records,
    more,
    onOpen,
  }) {
    const t = storefrontText(language);
    const [all, setAll] = useState(false);
    const title = heading ?? recordKindText(t, kind);
    const shown = all ? records : records.slice(0, FIRST);
    return (
      <section
        className="vy-sf-entitlements"
        aria-label={title}
        data-records={kind}
      >
        <div className="vy-sf-entitlements-head">
          <h3>{title}</h3>
        </div>
        <ul className="vy-sf-entitlement-rows">
          {shown.map((item) => {
            const facts = [
              item.count !== undefined && item.count > 1
                ? t("recordCount", { count: item.count })
                : "",
              item.role ? recordRoleText(t, item.role) : "",
              item.startsAt !== undefined && item.endsAt !== undefined
                ? windowText(language, item.startsAt, item.endsAt)
                : item.endsAt !== undefined
                  ? t("recordDueBack", {
                      time: momentText(language, item.endsAt),
                    })
                  : item.startsAt !== undefined
                    ? momentText(language, item.startsAt)
                    : "",
              item.orderNumber
                ? item.since !== undefined
                  ? t("recordOrdered", {
                      number: item.orderNumber,
                      date: dateText(language, item.since),
                    })
                  : t("recordOrder", { number: item.orderNumber })
                : item.since !== undefined
                  ? t("recordSince", { date: dateText(language, item.since) })
                  : "",
              item.open ? t("recordOpen", { count: item.open }) : "",
              item.orderState ?? "",
              item.model ? t("recordPartOf", { offer: item.model }) : "",
            ].filter(Boolean);
            return (
              <li
                key={item.id}
                className="vy-sf-entitlement-row"
                data-state={item.state}
              >
                <div>
                  <strong>{item.title}</strong>
                  {facts.length > 0 && <small>{facts.join(" · ")}</small>}
                  {item.amounts.length > 0 && (
                    <small>
                      {item.amounts
                        .map(
                          (entry) =>
                            `${recordAmountText(t, entry.kind)}: ${money(language, entry.currency, entry.amount)}`,
                        )
                        .join(" · ")}
                    </small>
                  )}
                </div>
                <span
                  className={`vy-sf-badge${item.late ? " vy-sf-badge-late" : ""}`}
                >
                  {item.late
                    ? t("recordLate")
                    : recordStateText(t, kind, item.state)}
                </span>
                {onOpen && item.orderId && (
                  <Button
                    type="button"
                    tone="secondary"
                    aria-label={`${t("viewOrder")}: ${item.orderNumber || item.title}`}
                    onClick={() => onOpen({ kind: "order", id: item.orderId! })}
                  >
                    {t("viewOrder")}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
        {records.length > FIRST && (
          <Button
            type="button"
            tone="secondary"
            aria-expanded={all}
            onClick={() => setAll(!all)}
          >
            {all
              ? t("recordsFewer")
              : t("recordsAll", { count: records.length })}
          </Button>
        )}
        {more && <p>{t("recordsOlder")}</p>}
      </section>
    );
  },
});
