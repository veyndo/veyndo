/** The offers of the shop with the version on sale: a new version with another name, other prices or access terms, the end of a sale and putting an offer back on sale. */
import { useState } from "react";
import {
  Button,
  Card,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import TranslationFields from "../../../../../frontend/src/shared/geography/TranslationFields";
import type { TextMap } from "../../../../../frontend/src/shared/geography/geography-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import NotForSale from "./NotForSale";
import { useOfferText } from "./offer-i18n";
import { usePromiseText } from "./promise-i18n";
import {
  changedTexts,
  useShopOffers,
  type AccessTerms,
  type AfterFullRefund,
  type OfferLine,
  type ShopOffer,
} from "./shop-offers";
import "./modular.css";

const states = {
  on_sale: "onSale",
  replaced: "replaced",
  withdrawn: "withdrawn",
} as const;

const afterRefund = {
  stays: { choice: "accessStays", fact: "staysAfterRefund" },
  ends: { choice: "accessEnds", fact: "endsWithRefund" },
} as const;

type Entered = {
  product: string;
  days: string;
  maxUses: string;
  afterFullRefund: AfterFullRefund;
};

/** What the merchant entered: the texts by language, prices and terms by line. */
type Draft = {
  texts?: TextMap;
  lines: Record<string, Entered | undefined>;
};

const entered = (line: OfferLine): Entered => ({
  product: line.product ?? "",
  days: line.accessTerms.days?.toString() ?? "",
  maxUses: line.accessTerms.maxUses?.toString() ?? "",
  afterFullRefund: line.accessTerms.afterFullRefund,
});
/** The version of the business model an offer sells. Its name, prices and access terms are counted apart from it. */
const modelVersion = (offer: ShopOffer) =>
  (
    offer.versions.find((entry) => entry.version === offer.version) ??
    offer.versions[0]
  )?.model
    .split("@")
    .at(-1);
const count = (value: string) => (value.trim() ? Number(value) : null);

/** Only what differs from the version on sale; the server keeps everything else. */
function changes(offer: ShopOffer, draft: Draft) {
  const priceProducts: Record<string, string> = {};
  const accessTerms: Record<string, AccessTerms> = {};
  for (const line of offer.lines) {
    const next = draft.lines[line.lineId];
    if (!next) continue;
    const before = entered(line);
    if (next.product.trim() && next.product.trim() !== before.product)
      priceProducts[line.lineId] = next.product.trim();
    if (
      next.days !== before.days ||
      next.maxUses !== before.maxUses ||
      next.afterFullRefund !== before.afterFullRefund
    )
      accessTerms[line.lineId] = {
        days: count(next.days),
        maxUses: count(next.maxUses),
        afterFullRefund: next.afterFullRefund,
      };
  }
  const translations = changedTexts(
    offer.translations,
    draft.texts ?? offer.translations,
  );
  return { priceProducts, accessTerms, translations };
}

export default function OffersPanel({
  request,
  canWrite,
  changed,
  onChanged,
}: {
  request: RequestFn;
  canWrite: boolean;
  /** A new number reads the offers again, for example after a model was published. */
  changed?: number;
  onChanged?: () => void;
}) {
  const { o } = useOfferText();
  const { modelName } = useModularText();
  const { lineName } = usePromiseText();
  const { locale } = useLocale();
  const read = useShopOffers(request, changed);
  const [open, setOpen] = useState<{ id: string; draft: Draft }>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{
    tone: "positive" | "danger";
    text: string;
  }>();
  const model = (offer: ShopOffer) =>
    [modelName(offer.modelId), modelVersion(offer)].filter(Boolean).join(" ");
  /** The name buyers read; an offer without one goes by its model and the version of it. */
  const name = (offer: ShopOffer) => offer.name ?? model(offer);

  async function send(
    offer: ShopOffer,
    step: "revise" | "withdraw",
    body = {},
  ) {
    setBusy(true);
    setNotice(undefined);
    try {
      const { offer: now } = (await request(
        `/api/merchant/commerce/offers/${step}`,
        {
          offerId: offer.id,
          // An offer nobody sells has no version the change could replace.
          ...(offer.state !== "withdrawn"
            ? { expectedVersion: offer.version }
            : {}),
          ...body,
        },
      )) as { offer: ShopOffer };
      setNotice({
        tone: "positive",
        text: o(step === "revise" ? "published" : "saleEnded", {
          offer: name(now),
          version: now.version,
        }),
      });
      setOpen(undefined);
      onChanged?.();
    } catch (error) {
      setNotice({
        tone: "danger",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setBusy(false);
      read.refetch();
    }
  }

  function editor(offer: ShopOffer, draft: Draft) {
    const fields = changes(offer, draft);
    const nothing = Object.values(fields).every(
      (stated) => !Object.keys(stated).length,
    );
    const set = (line: OfferLine, value: Partial<Entered>) =>
      setOpen({
        id: offer.id,
        draft: {
          ...draft,
          lines: {
            ...draft.lines,
            [line.lineId]: {
              ...(draft.lines[line.lineId] ?? entered(line)),
              ...value,
            },
          },
        },
      });
    return (
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void send(offer, "revise", fields);
        }}
      >
        <fieldset disabled={busy}>
          <legend>{o("shownToBuyers")}</legend>
          <p>{o("shownToBuyersHint")}</p>
          <TranslationFields
            value={draft.texts ?? offer.translations}
            onChange={(texts) =>
              setOpen({ id: offer.id, draft: { ...draft, texts } })
            }
            locales={read.data?.locales ?? []}
            mainLocale={read.data?.mainLocale ?? ""}
            required={false}
          />
        </fieldset>
        {offer.lines.map((line) => {
          const value = draft.lines[line.lineId] ?? entered(line);
          return (
            <fieldset key={line.lineId} disabled={busy}>
              <legend>{lineName(line, offer.lines)}</legend>
              <div className="model-fields">
                <Field
                  label={o("priceProduct")}
                  hint={
                    value.product.trim() === line.product && line.productName
                  }
                >
                  <TextInput
                    value={value.product}
                    onChange={(event) =>
                      set(line, { product: event.target.value })
                    }
                  />
                </Field>
                {line.commitment === "grant_access" && (
                  <>
                    <Field label={o("accessDays")}>
                      <TextInput
                        type="number"
                        min={1}
                        value={value.days}
                        onChange={(event) =>
                          set(line, { days: event.target.value })
                        }
                      />
                    </Field>
                    <Field label={o("accessUses")}>
                      <TextInput
                        type="number"
                        min={1}
                        value={value.maxUses}
                        onChange={(event) =>
                          set(line, { maxUses: event.target.value })
                        }
                      />
                    </Field>
                    <Field label={o("afterFullRefund")}>
                      <Select
                        value={value.afterFullRefund}
                        onChange={(event) =>
                          set(line, {
                            afterFullRefund: event.target
                              .value as AfterFullRefund,
                          })
                        }
                      >
                        {(["stays", "ends"] as const).map((one) => (
                          <option key={one} value={one}>
                            {o(afterRefund[one].choice)}
                          </option>
                        ))}
                      </Select>
                    </Field>
                  </>
                )}
              </div>
            </fieldset>
          );
        })}
        <Stack direction="row" gap="3" wrap>
          <Button type="submit" tone="primary" disabled={busy || nothing}>
            {o("publishVersion", {
              version: Math.max(...offer.versions.map((v) => v.version), 1) + 1,
            })}
          </Button>
          <Button type="button" onClick={() => setOpen(undefined)}>
            {o("cancel")}
          </Button>
        </Stack>
      </form>
    );
  }

  const offers = read.data?.offers ?? [];
  return (
    <Card level={2} title={o("offers")} aria-label={o("offers")}>
      <p>{o("offersHint")}</p>
      {notice && <Notice tone={notice.tone}>{notice.text}</Notice>}
      {read.status === "error" && (
        <Notice
          tone="danger"
          action={
            <Button type="button" onClick={() => read.refetch()}>
              {o("retry")}
            </Button>
          }
        >
          {(read.error as Error).message}
        </Notice>
      )}
      {read.data && !offers.length && <p>{o("offersEmpty")}</p>}
      <ul className="model-list">
        {offers.map((offer) => {
          const selling = offer.state !== "withdrawn";
          const step = (key: "change" | "withdraw" | "sellAgain") => ({
            children: o(key),
            "aria-label": o("about", { step: o(key), offer: name(offer) }),
          });
          return (
            <li key={offer.id} aria-label={offer.id}>
              <div className="model-list-row">
                <strong>{name(offer)}</strong>
                {offer.name && <small>{model(offer)}</small>}
                <span className="agent-grid-tag">{o(states[offer.state])}</span>
                {offer.unitMinor !== null && offer.currency && (
                  <strong>
                    {formatMinorUnits(offer.unitMinor, offer.currency, locale)}
                  </strong>
                )}
                {offer.versions.length > 1 && (
                  <small>
                    {o("version", {
                      version: offer.version,
                      count: offer.versions.length,
                    })}
                  </small>
                )}
              </div>
              {offer.description && <p>{offer.description}</p>}
              {offer.state === "replaced" && <p>{o("replacedHint")}</p>}
              {offer.state === "on_sale" &&
                offer.buyable === false &&
                !!offer.missing?.length && (
                  <NotForSale missing={offer.missing} lines={offer.lines} />
                )}
              <ul className="model-facts">
                {offer.lines.map((line) => (
                  <li key={line.lineId}>
                    {lineName(line, offer.lines)}:{" "}
                    <strong>
                      {line.productName ??
                        line.product ??
                        o(
                          line.resourceType === "catalog_product"
                            ? "chosenProduct"
                            : "noProduct",
                        )}
                    </strong>
                    {line.productName && ` ${line.product}`}
                    {typeof line.soldAlone === "boolean" &&
                      ` · ${o(line.soldAlone ? "alsoAlone" : "onlyInTime")}`}
                    {line.accessTerms.days !== null &&
                      ` · ${o("daysOfAccess", { days: line.accessTerms.days })}`}
                    {line.accessTerms.maxUses !== null &&
                      ` · ${o("usesOfAccess", { uses: line.accessTerms.maxUses })}`}
                    {line.commitment === "grant_access" &&
                      ` · ${o(afterRefund[line.accessTerms.afterFullRefund].fact)}`}
                  </li>
                ))}
              </ul>
              {canWrite &&
                (open?.id === offer.id ? (
                  editor(offer, open.draft)
                ) : (
                  <Stack direction="row" gap="2" wrap>
                    {selling ? (
                      <>
                        <Button
                          type="button"
                          size="sm"
                          disabled={busy}
                          onClick={() =>
                            setOpen({ id: offer.id, draft: { lines: {} } })
                          }
                          {...step("change")}
                        />
                        <Button
                          type="button"
                          size="sm"
                          disabled={busy}
                          title={o("withdrawHint")}
                          onClick={() => void send(offer, "withdraw")}
                          {...step("withdraw")}
                        />
                      </>
                    ) : (
                      <Button
                        type="button"
                        size="sm"
                        disabled={busy}
                        onClick={() => void send(offer, "revise")}
                        {...step("sellAgain")}
                      />
                    )}
                  </Stack>
                ))}
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
