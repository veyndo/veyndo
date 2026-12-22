/** Interface patterns over the shop's bookable capacity: free days, time slots, occupancy and who booked what. */
import { useState } from "react";
import { Badge, Button, Field, TextInput } from "../../../kit/ui";
import { freeUnits, nextDays, type Period } from "../../commerce/capacity";
import { CALENDAR_DAYS, type PoolWindows } from "../pattern-data";
import {
  reserveAction,
  reserveArgs,
  takesQuantity,
  withQuantity,
} from "../pattern-input";
import {
  Empty,
  Meter,
  Shown,
  usePatternFormat,
  usePatternView,
} from "../pattern-view";

const nowSeconds = () => Math.floor(Date.now() / 1000);

export function QuantityStepper() {
  const { t, verbName } = usePatternFormat();
  const { actions, quantity, setQuantity } = usePatternView();
  const taking = actions.filter(
    (action) => action.executable && takesQuantity(action),
  );
  if (!taking.length) return <Empty text="noQuantity" />;
  return (
    <div className="vy-pat-list">
      <div className="vy-pat-stepper">
        <Button
          type="button"
          tone="secondary"
          aria-label={t("less")}
          disabled={quantity <= 1}
          onClick={() => setQuantity(quantity - 1)}
        >
          -
        </Button>
        <strong aria-live="polite">
          {t("quantity")}: {quantity}
        </strong>
        <Button
          type="button"
          tone="secondary"
          aria-label={t("more")}
          onClick={() => setQuantity(quantity + 1)}
        >
          +
        </Button>
      </div>
      <p className="vy-glass-action-desc">
        {t("sentWith", {
          actions: [...new Set(taking.map((one) => verbName(one.verb)))].join(
            ", ",
          ),
        })}
      </p>
    </div>
  );
}

export function AvailabilityCalendar() {
  const { t, locale } = usePatternFormat();
  const { data } = usePatternView();
  const days = nextDays(nowSeconds(), CALENDAR_DAYS);
  const name = new Intl.DateTimeFormat(locale, {
    weekday: "short",
    day: "2-digit",
    month: "2-digit",
  });
  return (
    <Shown source={data.windows} empty="noPools">
      {(pools) => (
        <div className="vy-pat-list">
          {pools.map((pool) => (
            <section key={pool.resourceKey} aria-label={pool.resourceKey}>
              <strong>{pool.resourceKey}</strong>
              <ol className="vy-pat-days">
                {days.map((day) => {
                  const free = freeUnits(pool.total, pool.windows, day);
                  return (
                    <li key={day.startsAt} data-free={free}>
                      <small>{name.format(day.startsAt * 1000)}</small>
                      <Badge tone={free ? "positive" : "warning"}>
                        {t("free", { free, total: pool.total })}
                      </Badge>
                    </li>
                  );
                })}
              </ol>
            </section>
          ))}
        </div>
      )}
    </Shown>
  );
}

/** The value of a local date-time field as seconds; an unfinished entry is no time. */
const seconds = (value: string) => {
  const at = new Date(value).getTime();
  return Number.isFinite(at) ? Math.floor(at / 1000) : undefined;
};

function PoolSlots({ pool }: { pool: PoolWindows }) {
  const { t, span } = usePatternFormat();
  const { data, actions, busy, quantity, run } = usePatternView();
  const [period, setPeriod] = useState<Period>();
  const [starts, setStarts] = useState("");
  const [ends, setEnds] = useState("");
  const offers = data.offers.state === "ready" ? data.offers.value : [];
  const declared = offers
    .filter((offer) => offer.pools.includes(pool.resourceKey))
    .flatMap((offer) => offer.slots);
  const entered = (from: string, to: string) => {
    const startsAt = seconds(from);
    const endsAt = seconds(to);
    setPeriod(
      startsAt !== undefined && endsAt !== undefined && endsAt > startsAt
        ? { startsAt, endsAt }
        : undefined,
    );
  };
  const reserve = reserveAction(actions, pool.resourceKey);
  const same = (slot: Period) =>
    slot.startsAt === period?.startsAt && slot.endsAt === period.endsAt;
  const free = period && freeUnits(pool.total, pool.windows, period);
  return (
    <section aria-label={pool.resourceKey} className="vy-pat-list">
      <strong>{pool.resourceKey}</strong>
      {declared.length > 0 ? (
        <div
          className="vy-pat-chips"
          role="radiogroup"
          aria-label={t("pat_time_slot_picker")}
        >
          {declared.map((slot) => (
            <button
              key={`${slot.startsAt}-${slot.endsAt}`}
              type="button"
              role="radio"
              className="vy-pat-chip"
              aria-checked={same(slot)}
              onClick={() =>
                setPeriod({ startsAt: slot.startsAt, endsAt: slot.endsAt })
              }
            >
              <span>{span(slot)}</span>
              <Badge tone="neutral">
                {t("free", {
                  free: freeUnits(pool.total, pool.windows, slot),
                  total: pool.total,
                })}
              </Badge>
            </button>
          ))}
        </div>
      ) : (
        <>
          <Field label={t("start")}>
            <TextInput
              type="datetime-local"
              value={starts}
              onChange={(e) => {
                setStarts(e.target.value);
                entered(e.target.value, ends);
              }}
            />
          </Field>
          <Field label={t("end")}>
            <TextInput
              type="datetime-local"
              value={ends}
              onChange={(e) => {
                setEnds(e.target.value);
                entered(starts, e.target.value);
              }}
            />
          </Field>
        </>
      )}
      {period && (
        <p className="vy-glass-action-desc" role="status">
          {t("chosenTime", { time: span(period) })} ·{" "}
          {t("free", { free: free!, total: pool.total })}
        </p>
      )}
      {reserve && (
        <Button
          type="button"
          tone="secondary"
          disabled={busy || !period || free! < quantity}
          onClick={() =>
            void run(
              reserve,
              withQuantity(
                reserve,
                reserveArgs(pool.resourceKey, period!),
                quantity,
              ),
            )
          }
        >
          {t("reserve")}
        </Button>
      )}
    </section>
  );
}

export function TimeSlotPicker() {
  const { data } = usePatternView();
  return (
    <Shown source={data.windows} empty="noPools">
      {(pools) => (
        <div className="vy-pat-list">
          {pools.map((pool) => (
            <PoolSlots key={pool.resourceKey} pool={pool} />
          ))}
        </div>
      )}
    </Shown>
  );
}

export function OccupancySchedule() {
  const { t, span } = usePatternFormat();
  const { data } = usePatternView();
  const now = nowSeconds();
  return (
    <Shown source={data.windows} empty="noPools">
      {(pools) => (
        <div className="vy-pat-list">
          {pools.map((pool) => {
            const taken =
              pool.total -
              freeUnits(pool.total, pool.windows, {
                startsAt: now,
                endsAt: now + 1,
              });
            const next = pool.windows
              .filter((window) => window.endsAt > now)
              .sort((a, b) => a.startsAt - b.startsAt);
            return (
              <section
                key={pool.resourceKey}
                aria-label={pool.resourceKey}
                className="vy-pat-list"
              >
                <strong>{pool.resourceKey}</strong>
                <span>{t("takenNow", { taken, total: pool.total })}</span>
                <Meter
                  label={pool.resourceKey}
                  value={taken}
                  max={pool.total}
                />
                {next.length === 0 ? (
                  <Empty text="noReservations" />
                ) : (
                  <ol className="vy-pat-rail">
                    {next.map((window, i) => (
                      <li key={i}>
                        {window.quantity} × {span(window)}
                      </li>
                    ))}
                  </ol>
                )}
              </section>
            );
          })}
        </div>
      )}
    </Shown>
  );
}

export function ResourcePlanner() {
  const { t, span, stateName } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown
      source={data.reservations}
      empty="noReservations"
      isEmpty={(list) => list.rows.length === 0}
    >
      {({ rows, total }) => (
        <div className="vy-pat-list">
          {[...new Set(rows.map((row) => row.name))].map((resource) => (
            <section key={resource} aria-label={resource}>
              <strong>{resource}</strong>
              <ol className="vy-pat-rail">
                {rows
                  .filter((row) => row.name === resource)
                  .sort(
                    (a, b) =>
                      (a.period?.startsAt ?? 0) - (b.period?.startsAt ?? 0),
                  )
                  .map((row) => (
                    <li key={row.id} data-row={row.id}>
                      {row.count?.value} × {span(row.period ?? {})} ·{" "}
                      {stateName(row.state)}
                      {row.order && ` · ${row.order}`}
                    </li>
                  ))}
              </ol>
            </section>
          ))}
          {total > rows.length && (
            <p className="vy-glass-action-desc">
              {t("latest", { shown: rows.length, total })}
            </p>
          )}
        </div>
      )}
    </Shown>
  );
}
