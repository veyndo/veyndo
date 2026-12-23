/** Editable tax classes and explicit fallback/country rates with destination rules using native Rule Builder references. */
import {
  Badge,
  Button,
  Field,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import { useWorkspaceText } from "../../../../../frontend/src/shared/i18n/workspace-i18n";
import { useState } from "react";
import ConfirmDialog from "../../../../../frontend/src/shared/ui/ConfirmDialog";
import TranslationFields from "../../../../../frontend/src/shared/geography/TranslationFields";
import {
  inheritedText,
  type DestinationRule,
  type TaxClass,
} from "../../../../../frontend/src/shared/geography/geography-types";
import {
  internationalWords,
  useInternationalText,
} from "../../../../../frontend/src/shared/i18n/international-i18n";
import type { InternationalProps } from "./CommerceSettings";
import DestinationRuleEditor from "./DestinationRuleEditor";
export default function TaxSettings({
  config,
  patch,
  countries,
  request,
  channel,
}: InternationalProps) {
  const { w } = useWorkspaceText();
  const { rate } = useMeasures();
  const { i, locale } = useInternationalText();
  const [selected, setSelected] = useState(config.taxes[0]?.id),
    [rule, setRule] = useState<string | null>(null);
  const [removing, setRemoving] = useState<"tax" | "rule" | null>(null);
  const tax = config.taxes.find((t) => t.id === selected) ?? config.taxes[0];
  const label = (t: TaxClass) =>
    inheritedText(t.translations ?? {}, locale, config.mainLocale, "name") ||
    t.id;
  const update = (v: Partial<TaxClass>) =>
    patch({
      taxes: config.taxes.map((t) => (t.id === tax.id ? { ...t, ...v } : t)),
    });
  const addRule = () => {
    const r: DestinationRule = {
      id: `tax-${crypto.randomUUID().slice(0, 8)}`,
      country: config.countries[0],
      rate: tax.rates[config.countries[0]] ?? tax.defaultRate ?? 0,
      priority: 0,
      states: [],
      postalCodes: [],
      postalPrefixes: [],
      postalFrom: null,
      postalTo: null,
      activeFrom: null,
      activeUntil: null,
      condition: null,
    };
    update({ rules: [...(tax.rules ?? []), r] });
    setRule(r.id);
  };
  return (
    <div className="intl-master-detail">
      <aside className="intl-record-list">
        {config.taxes.map((t) => (
          <button
            type="button"
            key={t.id}
            aria-pressed={tax?.id === t.id}
            onClick={() => {
              setSelected(t.id);
              setRule(null);
            }}
          >
            <span>
              <strong>{label(t)}</strong>
              <small>
                {t.id} · {t.rules?.length ?? 0} {i("destinationRules")}
              </small>
            </span>
          </button>
        ))}
        <Button
          type="button"
          disabled={channel}
          onClick={() => {
            const id = `class-${crypto.randomUUID().slice(0, 8)}`;
            patch({
              taxes: [
                ...config.taxes,
                {
                  id,
                  rates: {},
                  defaultRate: null,
                  translations: {
                    [config.mainLocale]: {
                      name: internationalWords.newTax[
                        (
                          { en: 0, de: 1, fr: 2, es: 3 } as Record<
                            string,
                            number
                          >
                        )[config.mainLocale.split("-")[0]] ?? 0
                      ],
                    },
                  },
                  rules: [],
                },
              ],
            });
            setSelected(id);
            setRule(null);
          }}
        >
          + {i("newTax")}
        </Button>
      </aside>
      {tax && (
        <div className="intl-record" key={tax.id}>
          <div className="intl-section-heading">
            <h3>{label(tax)}</h3>
            <Badge>{tax.id}</Badge>
          </div>
          <TranslationFields
            nameOnly
            locales={config.locales}
            mainLocale={config.mainLocale}
            value={tax.translations ?? {}}
            onChange={(translations) => update({ translations })}
          />
          <Field label={i("defaultRate")}>
            <TextInput
              type="number"
              min={0}
              max={100}
              step="0.001"
              placeholder={i("noDefault")}
              value={tax.defaultRate ?? ""}
              onChange={(e) =>
                update({
                  defaultRate:
                    e.target.value === "" ? null : Number(e.target.value),
                })
              }
            />
          </Field>
          <div className="intl-section-heading">
            <h3>{w("specialTax")}</h3>
            <Button type="button" onClick={addRule}>
              + {i("newRule")}
            </Button>
          </div>
          <p className="intl-hint">{w("specialHint")}</p>
          <div className="intl-rule-list">
            {(tax.rules ?? []).map((r) => (
              <button
                type="button"
                key={r.id}
                aria-pressed={r.id === rule}
                onClick={() => setRule(rule === r.id ? null : r.id)}
              >
                <span>
                  <strong>
                    {r.country} {r.states.join(" · ")}
                  </strong>
                  <small>
                    {r.id} · {i("priority")} {r.priority}
                  </small>
                </span>
                <strong>{rate(r.rate)}</strong>
              </button>
            ))}
          </div>
          {(tax.rules ?? [])
            .filter((r) => r.id === rule)
            .map((r) => (
              <DestinationRuleEditor
                key={r.id}
                value={r}
                countries={countries}
                request={request}
                config={config}
                onChange={(value) =>
                  update({
                    rules: tax.rules!.map((v) => (v.id === r.id ? value : v)),
                  })
                }
                onRemove={() => setRemoving("rule")}
              />
            ))}
          <h3>{w("baseRates")}</h3>
          <div className="intl-rates">
            {config.countries.map((code) => (
              <label key={code}>
                <span>
                  <strong>
                    {countries.find((c) => c.code === code)?.name[
                      locale.split("-")[0]
                    ] ?? code}
                  </strong>
                  <small>{code}</small>
                </span>
                <input
                  aria-label={`${code} ${i("rate")}`}
                  type="number"
                  min={0}
                  max={100}
                  step="0.001"
                  placeholder={
                    tax.defaultRate == null ? "—" : `${tax.defaultRate}`
                  }
                  value={tax.rates[code] ?? ""}
                  onChange={(e) => {
                    const rates = { ...tax.rates };
                    if (e.target.value === "") delete rates[code];
                    else rates[code] = Number(e.target.value);
                    update({ rates });
                  }}
                />
                <span>%</span>
              </label>
            ))}
          </div>
          {!["standard", "reduced"].includes(tax.id) && (
            <Button
              type="button"
              disabled={channel}
              onClick={() => setRemoving("tax")}
            >
              {i("remove")}
            </Button>
          )}
        </div>
      )}
      {removing && tax && (
        <ConfirmDialog
          title={w("deleteTitle")}
          onCancel={() => setRemoving(null)}
          onConfirm={() => {
            if (removing === "tax") {
              patch({ taxes: config.taxes.filter((t) => t.id !== tax.id) });
              setSelected(config.taxes[0].id);
            } else {
              update({ rules: tax.rules!.filter((r) => r.id !== rule) });
              setRule(null);
            }
            setRemoving(null);
          }}
        >
          <p>{w("deleteHint")}</p>
        </ConfirmDialog>
      )}
    </div>
  );
}
