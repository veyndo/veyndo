/** The offers of the shop with the version on sale: a new version with another name, other prices or access terms, the end of a sale and putting an offer back on sale. */
import { useState } from "react";
import {
  Button,
  Notice,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import TranslationFields from "../../../../../frontend/src/shared/geography/TranslationFields";
import type { TextMap } from "../../../../../frontend/src/shared/geography/geography-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import { useOfferText } from "./offer-i18n";
import {
  changedTexts,
  useShopOffers,
  type AccessTerms,
  type OfferLine,
  type ShopOffer,
} from "./shop-offers";

const states = {
  on_sale: "onSale",
  replaced: "replaced",
  withdrawn: "withdrawn",
} as const;

/** What the merchant entered: the texts by language, prices and terms by line. */
type Draft = {
  texts?: TextMap;
  lines: Record<
    string,
    { product: string; days: string; maxUses: string } | undefined
  >;
};

const entered = (line: OfferLine) => ({
  product: line.product ?? "",
  days: line.accessTerms.days?.toString() ?? "",
  maxUses: line.accessTerms.maxUses?.toString() ?? "",
});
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
    if (next.days !== before.days || next.maxUses !== before.maxUses)
      accessTerms[line.lineId] = {
        days: count(next.days),
        maxUses: count(next.maxUses),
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
  const { locale } = useLocale();
  const read = useShopOffers(request, changed);
  const [open, setOpen] = useState<{ id: string; draft: Draft }>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{
    tone: "positive" | "danger";
    text: string;
  }>();
  const name = (offer: ShopOffer) => offer.name ?? modelName(offer.modelId);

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
    const set = (line: OfferLine, value: Partial<ReturnType<typeof entered>>) =>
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
            <fieldset key={line.lineId} className="field-row" disabled={busy}>
              <legend>{line.lineId}</legend>
              <label>
                {o("priceProduct")}
                <TextInput
                  value={value.product}
                  onChange={(event) =>
                    set(line, { product: event.target.value })
                  }
                />
              </label>
              {line.commitment === "grant_access" && (
                <>
                  <label>
                    {o("accessDays")}
                    <TextInput
                      type="number"
                      min={1}
                      value={value.days}
                      onChange={(event) =>
                        set(line, { days: event.target.value })
                      }
                    />
                  </label>
                  <label>
                    {o("accessUses")}
                    <TextInput
                      type="number"
                      min={1}
                      value={value.maxUses}
                      onChange={(event) =>
                        set(line, { maxUses: event.target.value })
                      }
                    />
                  </label>
                </>
              )}
            </fieldset>
          );
        })}
        <Stack direction="row" gap="2">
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
    <section className="panel" aria-label={o("offers")}>
      <h2>{o("offers")}</h2>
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
      <ul>
        {offers.map((offer) => {
          const selling = offer.state !== "withdrawn";
          const step = (key: "change" | "withdraw" | "sellAgain") => ({
            children: o(key),
            "aria-label": o("about", { step: o(key), offer: offer.id }),
          });
          return (
            <li key={offer.id} aria-label={offer.id}>
              <strong>{name(offer)}</strong> <code>{offer.id}</code>{" "}
              <span className="agent-grid-tag">{o(states[offer.state])}</span>{" "}
              {offer.state === "replaced" && <>{o("replacedHint")} </>}
              <small>
                {offer.versions.length
                  ? o("version", {
                      version: offer.version,
                      count: offer.versions.length,
                    })
                  : o("firstVersion")}
                {offer.unitMinor !== null &&
                  offer.currency &&
                  ` · ${formatMinorUnits(offer.unitMinor, offer.currency, locale)}`}
              </small>
              {offer.description && <p>{offer.description}</p>}
              <ul>
                {offer.lines.map((line) => (
                  <li key={line.lineId}>
                    {line.lineId}:{" "}
                    {line.product ??
                      o(
                        line.resourceType === "catalog_product"
                          ? "chosenProduct"
                          : "noProduct",
                      )}
                    {line.accessTerms.days !== null &&
                      ` · ${o("daysOfAccess", { days: line.accessTerms.days })}`}
                    {line.accessTerms.maxUses !== null &&
                      ` · ${o("usesOfAccess", { uses: line.accessTerms.maxUses })}`}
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
    </section>
  );
}
