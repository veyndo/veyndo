/** The values a shop states for the named inputs of an offer, chosen from the records of the sandbox where the kind is known. */
import { useState } from "react";
import {
  Field,
  Select,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import { useDebouncedValue } from "../../../../../../frontend/src/kit/query";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import type { Config } from "../../../../../../frontend/src/shared/api/shop-api";
import { useSharingText } from "./sharing-i18n";
import type { Share } from "./sharing-model";

type Known = { id: string; name?: string };
/** The part of the shop settings that holds the records of a kind. */
const SETTINGS: Record<
  string,
  "customerGroups" | "shipping" | "payments" | "taxes"
> = {
  customerGroup: "customerGroups",
  shippingMethod: "shipping",
  paymentMethod: "payments",
  taxRate: "taxes",
};
/** Kinds whose value is written out instead of naming a record. */
const WRITTEN = ["mail", "text", "webhook"];

function Choice({
  label,
  hint,
  known,
  value,
  onChange,
}: {
  label: string;
  hint?: string;
  known: Known[];
  value: string;
  onChange: (value: string) => void;
}) {
  const { t } = useSharingText();
  return (
    <Field label={label} hint={hint} required>
      <Select
        required
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        <option value="">{t("choose")}</option>
        {known.map(({ id, name }) => (
          <option key={id} value={id}>
            {name && name !== id ? `${name} (${id})` : id}
          </option>
        ))}
      </Select>
    </Field>
  );
}

/** Finds one product of the sandbox by its name or number. */
function Product({
  label,
  request,
  value,
  onChange,
}: {
  label: string;
  request: RequestFn;
  value: string;
  onChange: (value: string) => void;
}) {
  const { t } = useSharingText();
  const [query, setQuery] = useState("");
  const term = useDebouncedValue(query, 250);
  const found = useRead<{ elements: Known[] }>(
    request,
    `/api/merchant/products?active=true&limit=20&search=${encodeURIComponent(term)}`,
  );
  return (
    <div role="group" aria-label={label}>
      <Field label={`${label}: ${t("find")}`}>
        <TextInput
          type="search"
          maxLength={200}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </Field>
      <Choice
        label={label}
        known={found.data?.elements ?? []}
        value={value}
        onChange={onChange}
      />
    </div>
  );
}

export default function InputValues({
  inputs,
  shares = [],
  values,
  request,
  onChange,
}: {
  /** What each named input stands for. */
  inputs: Record<string, string>;
  /** What the partners among them get. */
  shares?: Share[];
  values: Record<string, string>;
  /** Reads the sandbox the version goes to. */
  request: RequestFn;
  onChange: (values: Record<string, string>) => void;
}) {
  const { t, input, locale } = useSharingText();
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 2,
  });
  /** What a partner gets, for every model that names it. */
  const paid = (name: string) =>
    shares
      .filter((share) => share.input === name)
      .map(({ model, role, shareBps }) =>
        t("shareHint", {
          share: percent.format(shareBps / 10000),
          model: model.split("@")[0]!,
          role,
        }),
      )
      .join(" ");
  const settings = useRead<{ data: Config }>(request, "/api/merchant/commerce");
  return (
    <fieldset>
      <legend>{t("inputs")}</legend>
      <Stack gap="4">
        {Object.entries(inputs).map(([name, kind]) => {
          const common = {
            label: `${input(kind)} (${name})`,
            value: values[name] ?? "",
            onChange: (value: string) => onChange({ ...values, [name]: value }),
          };
          const part = SETTINGS[kind];
          if (part)
            return (
              <Choice
                key={name}
                {...common}
                known={(settings.data?.data[part] as Known[] | undefined) ?? []}
              />
            );
          if (kind === "product")
            return <Product key={name} {...common} request={request} />;
          return (
            <Field
              key={name}
              label={common.label}
              hint={
                WRITTEN.includes(kind)
                  ? undefined
                  : paid(name) || t("inputHint")
              }
              required
            >
              <TextInput
                required
                type={kind === "mail" ? "email" : "text"}
                multiple={kind === "mail"}
                maxLength={200}
                value={common.value}
                onChange={(event) => common.onChange(event.target.value)}
              />
            </Field>
          );
        })}
      </Stack>
    </fieldset>
  );
}
