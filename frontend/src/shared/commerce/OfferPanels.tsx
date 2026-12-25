/** The four offer sections with live data and their loading, empty and unavailable states; the business-model page and placed site parts render exactly these. */
import { useId, useState, type ReactNode } from "react";
import {
  capacitySlot,
  chargePeriod,
  commitmentText,
  dateText,
  entitlementList,
  freeText,
  money,
  offerBundle,
  perPeriodText,
  storefrontText,
  usageMeter,
} from "../../kit/storefront";
import { Button, Field, Notice, TextInput } from "../../kit/ui";
import { meterUnitName } from "../i18n/meter-units-i18n";
import {
  offerLines,
  parseCustomTimeWindow,
  pricedBy,
  productIsChoice,
  readMetering,
  unknownCommitments,
  type BookedTime,
  type CommitmentSpec,
  type DeclaredSlot,
  type OfferBuildResult,
  type UsageTariff,
} from "./offer-model";
import {
  useBuyerCommerce,
  useCapacity,
  useOfferModels,
  useOfferShop,
  type BuyerEntitlement,
  type Offer,
} from "./offer-session";

type Text = ReturnType<typeof storefrontText>;
export type PanelNotice = {
  tone: "neutral" | "danger";
  text: string;
  /** Where the shopper goes on when this page cannot do the step. */
  link?: { href: string; label: string };
  /** What the shopper still has to do; the notice is over once it is done. */
  blocked?: OfferBuildResult["blockedReason"];
};

const Loading = ({ t }: { t: Text }) => <p role="status">{t("loading")}</p>;
const reason = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
/** The readable end of a stored subject reference such as `orders:entitlement:member_tier`. */
const subjectName = (subject: string) => subject.split(":").at(-1) || subject;

/** What usage costs, as the shopper agrees to it with the order. `period` is the interval the shop bills by; without one the shop closes its bills by hand, and the sentence names no interval. */
export function tariffText(
  tariff: UsageTariff,
  locale: string,
  t: Text,
  period?: string,
) {
  const currency = tariff.currency ?? "EUR";
  const digits =
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency,
    }).resolvedOptions().maximumFractionDigits ?? 2;
  const amount = (minor: number) =>
    money(locale, currency, minor / 10 ** digits);
  const every = perPeriodText(t, period);
  const named = (count: number) =>
    meterUnitName(count, tariff.unit || "unit", locale);
  const unit = named(1);
  const several = named(tariff.includedUnits ?? 0);
  const price = amount(tariff.minorPerUnit);
  const included = new Intl.NumberFormat(locale).format(
    tariff.includedUnits ?? 0,
  );
  const base = tariff.baseMinor ? `${amount(tariff.baseMinor)} ${every}` : "";
  const sentences = [
    ...(tariff.includedUnits
      ? [
          base
            ? t("usageTariff", { base, included, unit: several })
            : t("usageIncluded", { included, unit: several, period: every }),
          tariff.minorPerUnit ? t("usageThen", { price, unit }) : "",
        ]
      : [
          !base
            ? t("usageOnly", { price, unit })
            : tariff.minorPerUnit
              ? t("usagePlus", { base, price, unit })
              : `${base}.`,
        ]),
    tariff.capMinor === undefined
      ? ""
      : t("usageCap", { cap: `${amount(tariff.capMinor)} ${every}` }),
    tariff.taxBasis === "net" ? t("plusTax") : "",
  ].filter(Boolean);
  // A price on its own is a note, not a sentence.
  return sentences.length > 1
    ? sentences.join(" ")
    : sentences.join("").replace(/\.$/, "");
}

/** What a buyer calls a line: its product, else the kind of thing it is. */
function lineLabel(offer: Offer, line: CommitmentSpec, t: Text): string {
  const product = offer.productOf(line)?.name;
  if (product) return product;
  switch (line.resourceType) {
    case "capacity_window":
      return t("bookingKind");
    case "catalog_product":
      return t("productName");
    case "entitlement":
      return t("digitalKind");
    case "meter":
      return t("usageMeter");
    case "service_milestone":
      return t("serviceName");
    case "agreement":
      return t("quoteKind");
    default:
      return line.resourceKey ?? line.lineId;
  }
}

/** The names of the times of an offer: what is booked together, by its products. Two times that would read alike say what they are booked for. */
export function timeNames(offer: Offer, locale: string): string[] {
  const t = storefrontText(locale);
  const list = (names: string[]) =>
    new Intl.ListFormat(locale).format([...new Set(names)]);
  const linesOf = (time: BookedTime) =>
    offer.lines.filter((line) => time.lines.includes(line.lineId));
  const names = offer.times.map((time) =>
    list(linesOf(time).flatMap((line) => offer.productOf(line)?.name ?? [])),
  );
  return offer.times.map((time, index) => {
    const name = names[index];
    if (name && names.indexOf(name) === names.lastIndexOf(name)) return name;
    const kinds = linesOf(time).map((line) =>
      commitmentText(t, line.commitment),
    );
    return list(kinds) || t("bookingKind");
  });
}

/** The part of an offer the shopper takes instead of the others of its group. */
function PartChoice({
  offer,
  locale,
  t,
}: {
  offer: Offer;
  locale: string;
  t: Text;
}) {
  const name = useId();
  return offer.choices.map((group, i) => (
    <fieldset key={i} className="vy-sf-flow-step">
      <legend>{t("chooseOne")}</legend>
      {group.map(({ part, lines, taken, take }) => {
        const products = lines.map((line) => offer.productOf(line));
        const known = products.filter((product) => product !== undefined);
        const label = lines.map((line) => lineLabel(offer, line, t)).join(", ");
        const price = money(
          locale,
          known[0]?.currency ?? "EUR",
          known.reduce((sum, product) => sum + product.price, 0),
        );
        // A part without a product has no price, so nobody can take it.
        const sold = known.length === products.length;
        return (
          <label key={part}>
            <input
              type="radio"
              name={`${name}-${i}`}
              value={part}
              checked={taken}
              disabled={!sold}
              onChange={take}
            />
            <span>{sold ? t("partPrice", { part: label, price }) : label}</span>
          </label>
        );
      })}
    </fieldset>
  ));
}

/** Adds an offer and reports the outcome in the buyer's language. */
export async function addOffer(
  offer: Offer,
  t: Text,
): Promise<PanelNotice | undefined> {
  if (!offer.add) return undefined;
  try {
    const built = await offer.add();
    if (built.items.length)
      return {
        tone: "neutral",
        text: t("offerAddedStatus", {
          title: offer.model?.title || offer.model?.id || "",
        }),
      };
    const blocked = built.blockedReason ?? "undeclaredOffer";
    return {
      tone: "neutral",
      text: t(blocked, {
        commitment: unknownCommitments(offer.model).join(", "),
      }),
      blocked,
    };
  } catch (error) {
    return {
      tone: "danger",
      text: t("offerAddFailed", { reason: reason(error) }),
    };
  }
}

/** What a shopper cannot get, and for the merchant in the designer also the key that led nowhere. */
export function Unmatched({
  shopper,
  merchant,
}: {
  shopper: string;
  merchant: string;
}) {
  const { buyer } = useOfferShop();
  return (
    <Notice>
      {shopper}
      {buyer === "preview" && ` ${merchant}`}
    </Notice>
  );
}

/** One published offer: its product choice, lines, known prices and the purchase of the whole offer. The times to book stand between the choice and the price, as a buyer decides. */
export function OfferPanel({
  offer,
  locale,
  onProduct,
  onAdded,
  children,
}: {
  offer: Offer;
  locale: string;
  onProduct: (id: string) => void;
  /** Runs once the offer is in the cart, together with its times. */
  onAdded?: () => void;
  /** The times of the offer. */
  children?: ReactNode;
}) {
  const t = storefrontText(locale);
  const [notice, setNotice] = useState<PanelNotice>();
  const [busy, setBusy] = useState(false);
  if (offer.status === "loading") return <Loading t={t} />;
  if (offer.status === "error") return <Notice>{t("liveDataFailed")}</Notice>;
  const { model, lines } = offer;
  if (!model)
    return (
      <Unmatched
        shopper={t("offerUnavailable")}
        merchant={t("modelUnmatched", { model: offer.modelId })}
      />
    );
  if (!lines.length && !offer.choices.length)
    return <Notice>{t("undeclaredOffer")}</Notice>;
  const unknown = unknownCommitments(model);
  if (unknown.length)
    return (
      <Notice>
        {t("commitmentUnknown", { commitment: unknown.join(", ") })}
      </Notice>
    );
  const unmatched = lines
    .filter((line) => !offer.productOf(line))
    .flatMap((line) => pricedBy(model, line) ?? []);
  const priced = lines.map((line) => offer.productOf(line));
  const chosen = lines.find((line) => productIsChoice(model, line));
  const product = chosen && offer.productOf(chosen);
  const currency = priced.find((p) => p?.currency)?.currency ?? "EUR";
  const known = priced.filter((p) => p !== undefined);
  const title = product?.name ?? (model.title || model.id);
  const description = model.description || undefined;
  const props = offerBundle.parse({
    locale,
    bundleId: product?.id ?? model.id,
    // With a time to choose, the offer is named above it.
    title: children ? t("offerIncludes") : title,
    description: children ? undefined : description,
    currency,
    totalPrice: known.length
      ? known.reduce((sum, p) => sum + p.price, 0)
      : undefined,
    lines: lines.map((line, i) => ({
      id: line.lineId,
      label: lineLabel(offer, line, t),
      commitment: line.commitment,
      charge: line.charge,
      period: chargePeriod(line.period),
      note: line.tariff
        ? tariffText(line.tariff, locale, t, line.period)
        : offer.slotOf(line)?.label,
      price: priced[i]?.price,
      currency: priced[i]?.currency ?? currency,
    })),
  });
  const Part = offerBundle.Component;
  const later = offer.later.map((line) => lineLabel(offer, line, t));
  return (
    <>
      {children && (
        <header className="vy-sf-offer-head">
          <h3>{title}</h3>
          {description && <p>{description}</p>}
        </header>
      )}
      <PartChoice offer={offer} locale={locale} t={t} />
      {offer.choosesProduct && offer.products.length > 1 && (
        <label className="vy-sf-flow-picker">
          <span>{t("catalogProductSelect")}</span>
          <select
            value={product?.id ?? ""}
            onChange={(e) => onProduct(e.target.value)}
          >
            {!product && <option value="">{t("chooseProduct")}</option>}
            {offer.products.map((p) => (
              <option key={p.id} value={p.id}>
                {p.product_number ? `${p.name} (${p.product_number})` : p.name}
              </option>
            ))}
          </select>
        </label>
      )}
      {children}
      {offer.missingProduct ? (
        <Unmatched
          shopper={t("catalogProductRequired")}
          merchant={
            unmatched.length
              ? t("productUnmatched", {
                  key: [...new Set(unmatched)].join(", "),
                })
              : ""
          }
        />
      ) : !lines.length ? null : !props.ok ? (
        <Notice>{t("offerUnavailable")}</Notice>
      ) : (
        <Part
          {...props.props}
          onAddToCart={
            offer.add
              ? () => {
                  if (busy) return;
                  setBusy(true);
                  void addOffer(offer, t)
                    .then((outcome) => {
                      setNotice(outcome);
                      if (outcome?.tone === "neutral" && !outcome.blocked)
                        onAdded?.();
                    })
                    .finally(() => setBusy(false));
                }
              : undefined
          }
        />
      )}
      {later.length > 0 && (
        <p>{t("comesLater", { parts: later.join(", ") })}</p>
      )}
      {notice &&
        (!notice.blocked || offer.build().blockedReason === notice.blocked) && (
          <Notice tone={notice.tone}>{notice.text}</Notice>
        )}
    </>
  );
}

/** The bookable times of one pool: the offer's declared windows, or a free choice of start and end. */
export function CapacityPanel({
  resource,
  time = resource,
  slots,
  preset = slots[0]?.id,
  locale,
  title,
}: {
  resource: string;
  /** The booked time where an offer has several of this pool. */
  time?: string;
  slots: DeclaredSlot[];
  /** The declared window that counts while the shopper chose none. */
  preset?: string;
  locale: string;
  title?: string;
}) {
  const t = storefrontText(locale);
  const { windows, chooseWindow } = useOfferShop();
  const capacity = useCapacity(resource, time);
  const [failed, setFailed] = useState<DeclaredSlot>();
  const [invalid, setInvalid] = useState(false);
  const [busy, setBusy] = useState(false);
  const [custom, setCustom] = useState({ start: "", end: "" });
  if (capacity.loading) return <Loading t={t} />;
  if (capacity.error) return <Notice>{t("liveDataFailed")}</Notice>;
  if (!capacity.pool)
    return (
      <Unmatched
        shopper={t("capacityUnavailable")}
        merchant={t("poolUnmatched", { key: resource })}
      />
    );
  const chosen = windows.get(time);
  /** The time this shopper holds; it is taken for everybody else. */
  const held = chosen?.id ? chosen.slot : undefined;
  const heading = title || t("reserveSlot");
  const total = capacity.pool.totalCapacity;
  const isHeld = (slot: DeclaredSlot) => held?.id === slot.id;
  const isTaken = (slot: DeclaredSlot) =>
    !isHeld(slot) && capacity.remaining(slot) <= 0;
  const reserve = capacity.reserve;
  const hold = reserve
    ? async (slot: DeclaredSlot) => {
        if (busy) return;
        setBusy(true);
        setFailed(undefined);
        try {
          await reserve(slot);
        } catch {
          setFailed(slot);
        } finally {
          setBusy(false);
        }
      }
    : undefined;
  const problem = invalid
    ? t("customSlotInvalid")
    : failed &&
      (isTaken(failed)
        ? t("slotTaken")
        : t("slotReserveFailed", { slot: failed.label }));
  const status = problem ? (
    <Notice tone="danger">{problem}</Notice>
  ) : (
    held && <Notice>{t("slotReservedStatus", { slot: held.label })}</Notice>
  );
  if (slots.length) {
    const SlotPart = capacitySlot.Component;
    return (
      <>
        <SlotPart
          locale={locale}
          resourceKey={resource}
          title={heading}
          slots={slots.slice(0, 24).map((slot) => ({
            id: slot.id,
            label: slot.label,
            remaining: isHeld(slot) ? undefined : capacity.remaining(slot),
            total,
            selected: (chosen?.slot.id ?? preset) === slot.id,
          }))}
          onSelect={
            hold &&
            (({ value }) => {
              const slot = slots.find((s) => s.id === value);
              if (slot) void hold(slot);
            })
          }
        />
        {status}
      </>
    );
  }
  const enter = (next: typeof custom) => {
    setCustom(next);
    setFailed(undefined);
    setInvalid(false);
    // A window the shopper typed counts for the offer even before it is reserved.
    const slot = parseCustomTimeWindow(next.start, next.end, locale);
    chooseWindow(time, slot ? { slot } : undefined);
  };
  const slot = parseCustomTimeWindow(custom.start, custom.end, locale);
  return (
    <section
      aria-label={heading}
      className="vy-sf-slots vy-sf-slot-form modular-custom-slot"
    >
      <div className="vy-sf-slots-head">
        <span className="vy-sf-kicker">{t("chooseTime")}</span>
        <h3>{heading}</h3>
        {slot && !isHeld(slot) && !isTaken(slot) && (
          <small>{freeText(t, capacity.remaining(slot), total)}</small>
        )}
      </div>
      <div className="vy-sf-slot-fields">
        <Field label={t("customSlotStart")}>
          <TextInput
            type="datetime-local"
            value={custom.start}
            disabled={!hold}
            onChange={(e) => enter({ ...custom, start: e.target.value })}
          />
        </Field>
        <Field label={t("customSlotEnd")}>
          <TextInput
            type="datetime-local"
            value={custom.end}
            disabled={!hold}
            onChange={(e) => enter({ ...custom, end: e.target.value })}
          />
        </Field>
        {hold && (
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() => {
              setInvalid(!slot);
              if (slot) void hold(slot);
            }}
          >
            {t("reserveSlot")}
          </Button>
        )}
      </div>
      {status || (slot && isTaken(slot) && <Notice>{t("slotTaken")}</Notice>)}
    </section>
  );
}

function BuyerSection({
  label,
  heading,
  children,
}: {
  label: string;
  heading: string;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section
      className="vy-sf-entitlements"
      aria-labelledby={label === heading ? id : `${id}-label ${id}`}
    >
      <div className="vy-sf-entitlements-head">
        <span className="vy-sf-kicker" id={`${id}-label`}>
          {label}
        </span>
        <h3 id={id}>{heading}</h3>
      </div>
      {children}
    </section>
  );
}

/** What a buyer reads beside the state of a right: what comes first, or since when it is over. */
function standing(
  right: BuyerEntitlement,
  now: number,
  locale: string,
  t: Text,
): { state: "ended" | BuyerEntitlement["state"]; note?: string } {
  const day = (seconds: number) => dateText(locale, seconds);
  const { state, endedAt, endedWith: part, validFrom } = right;
  if (state === "revoked" && endedAt)
    return part
      ? { state: "ended", note: t("endedWith", { date: day(endedAt), part }) }
      : { state, note: t("endedOn", { date: day(endedAt) }) };
  if (state === "active" && validFrom && validFrom > now)
    return {
      state: "pending",
      note: t("startsOn", { date: day(validFrom) }),
    };
  const parts = (handover: boolean) =>
    (right.waitsFor ?? []).flatMap((one) =>
      one.handover === handover && one.title ? [one.title] : [],
    );
  const [received, done] = [parts(true), parts(false)];
  const note = [
    received.length && t("startsOnHandover", { parts: received.join(", ") }),
    done.length && t("startsAfter", { parts: done.join(", ") }),
  ]
    .filter(Boolean)
    .join(". ");
  return { state, ...(note && { note }) };
}

/** The signed-in customer's own access rights. */
export function EntitlementPanel({
  locale,
  holderLabel,
  optional = false,
}: {
  locale: string;
  holderLabel?: string;
  /** Beside an offer: a visitor who has none yet sees nothing about an account. */
  optional?: boolean;
}) {
  const t = storefrontText(locale);
  const { buyer, data, loading, error } = useBuyerCommerce();
  const { models } = useOfferModels();
  const label = holderLabel || t("yourAccount");
  if (data?.entitlements.length) {
    const Part = entitlementList.Component;
    return (
      <Part
        locale={locale}
        holderLabel={label}
        entitlements={data.entitlements.slice(0, 50).map((e) => ({
          id: e.id,
          subjectLabel: e.title ?? subjectName(e.subjectId),
          ...standing(e, data.now ?? Date.now() / 1000, locale, t),
          usedCount: e.usedCount,
          maxUses: e.maxUses ?? undefined,
        }))}
      />
    );
  }
  if (optional && buyer === "guest") return null;
  const granted =
    buyer === "preview"
      ? [
          ...new Set(
            (models ?? []).flatMap((model) =>
              model.source === "builtin"
                ? []
                : offerLines(model)
                    .filter((line) => line.commitment === "grant_access")
                    .map((line) => line.resourceKey ?? line.lineId),
            ),
          ),
        ]
      : [];
  return (
    <BuyerSection label={label} heading={t("entitlements")}>
      {loading ? (
        <Loading t={t} />
      ) : (
        <p role="status">
          {t(
            buyer === "preview"
              ? "entitlementsPreview"
              : error
                ? "liveDataFailed"
                : buyer === "guest"
                  ? "entitlementsSignIn"
                  : "entitlementsEmpty",
          )}
        </p>
      )}
      {granted.length > 0 && (
        <p>{t("entitlementsGranted", { subjects: granted.join(", ") })}</p>
      )}
    </BuyerSection>
  );
}

/** The signed-in customer's own consumption: a fixed period, else this month, else the latest recorded one. */
export function UsagePanel({
  locale,
  modelId = "",
  periodKey = "",
  optional = false,
}: {
  locale: string;
  modelId?: string;
  periodKey?: string;
  /** Beside an offer: a visitor without an account sees nothing about their usage. */
  optional?: boolean;
}) {
  const t = storefrontText(locale);
  const { buyer, data, loading, error } = useBuyerCommerce();
  const { models } = useOfferModels();
  const model = models?.find((m) => m.id === modelId);
  const terms = readMetering(model);
  const metered = offerLines(model).find((line) => line.tariff);
  const title = model?.title || t("usageMeter");
  const own = (data?.usage ?? []).filter(
    (u) => !terms || !u.unit || u.unit === terms.unit,
  );
  const month = new Date().toISOString().slice(0, 7);
  const period =
    periodKey ||
    (own.some((u) => u.periodKey === month) ? month : own[0]?.periodKey);
  const shown = own.filter((u) => u.periodKey === period).slice(0, 12);
  if (shown.length) {
    const Part = usageMeter.Component;
    return (
      <>
        {shown.map((u) => (
          <Part
            key={`${u.reference}:${u.unit}:${u.consumed}`}
            locale={locale}
            title={title}
            periodKey={u.periodKey}
            unit={meterUnitName(
              u.consumed,
              u.unit ?? terms?.unit ?? "",
              locale,
            )}
            consumed={u.consumed}
            included={u.included ?? terms?.included}
            ratedCharge={
              u.totalMinor === null
                ? undefined
                : u.totalMinor / 10 ** (u.currencyScale ?? 2)
            }
            currency={u.currency ?? undefined}
          />
        ))}
      </>
    );
  }
  if (optional && buyer === "guest") return null;
  return (
    <BuyerSection label={t("usageMeter")} heading={title}>
      {buyer === "customer" && loading ? (
        <Loading t={t} />
      ) : (
        <p role="status">
          {t(
            buyer === "preview"
              ? "usagePreview"
              : buyer === "guest"
                ? "usageSignIn"
                : error
                  ? "liveDataFailed"
                  : "usageEmpty",
          )}
        </p>
      )}
      {metered?.tariff ? (
        <p>{tariffText(metered.tariff, locale, t, metered.period)}</p>
      ) : (
        terms && (
          <p>
            {t("includedQuota", {
              included: terms.included,
              unit: meterUnitName(terms.included, terms.unit, locale),
            })}
          </p>
        )
      )}
    </BuyerSection>
  );
}
