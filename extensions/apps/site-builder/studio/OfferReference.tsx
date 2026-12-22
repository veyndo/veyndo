/** Pickers for the published offer and the bookable line a placed section refers to. */
import { useRead } from "../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import { Field, Select } from "../../../../frontend/src/kit/ui";
import {
  needsWindow,
  offerLines,
  type ModelSummary,
} from "../../../../frontend/src/shared/commerce/offer-model";
import { useDesignText } from "./design-i18n";

export default function OfferReference({
  kind,
  value,
  modelId,
  request,
  disabled,
  onChange,
}: {
  /** `offer-model` picks an offer, `offer-line` a bookable line of the picked offer. */
  kind: "offer-model" | "offer-line";
  value: string;
  modelId?: string;
  request: RequestFn;
  disabled: boolean;
  onChange: (id: string | undefined) => void;
}) {
  const t = useDesignText();
  const { data } = useRead<{ models?: ModelSummary[] }>(
    request,
    "/store-api/commerce/models",
    { staleMs: 60_000 },
  );
  const offers = (data?.models ?? []).filter((m) => offerLines(m).length);
  const options =
    kind === "offer-model"
      ? offers.map((m) => ({ id: m.id, name: m.title || m.id }))
      : offerLines(offers.find((m) => m.id === modelId))
          .filter(needsWindow)
          .map((line) => ({
            id: line.lineId,
            name: line.resourceKey
              ? `${line.lineId} (${line.resourceKey})`
              : line.lineId,
          }));
  return (
    <Field label={t(kind === "offer-model" ? "partOffer" : "partOfferLine")}>
      <Select
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value || undefined)}
      >
        <option value="">
          {t(kind === "offer-model" ? "partChooseOffer" : "partChooseLine")}
        </option>
        {value && data && !options.some((o) => o.id === value) && (
          <option value={value}>
            {value} · {t("partOfferGone")}
          </option>
        )}
        {options.map((o) => (
          <option key={o.id} value={o.id}>
            {o.name}
          </option>
        ))}
      </Select>
    </Field>
  );
}
