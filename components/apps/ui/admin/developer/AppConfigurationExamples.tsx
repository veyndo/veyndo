/** Editable situations of a product configuration: entered values, the expected surcharge or refusal, and what the module really gave. */
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import { useAppBenchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { textMap } from "./app-model";
import {
  currencyScale,
  maxExamples,
  newConfigurationExample,
  type ConfigurationExample,
  type ConfigurationResult,
} from "./app-examples";
import { AmountField, ValueField } from "./AppExampleInputs";
export default function AppConfigurationExamples({
  manifest,
  results,
  onChange,
}: {
  manifest: Manifest;
  results: ConfigurationResult[] | undefined;
  onChange: (m: Manifest) => void;
}) {
  const b = useAppBenchText(),
    { locale } = useLocale(),
    { language, mainLocale } = useContentLanguage();
  const configuration = manifest.configuration,
    inputs = configuration?.inputs;
  if (!configuration || !inputs) return null;
  const examples = inputs.examples ?? [],
    currency = configuration.currency,
    scale = currency ? currencyScale(currency) : 2;
  const save = (next: ConfigurationExample[]) =>
    onChange({
      ...manifest,
      configuration: {
        ...configuration,
        inputs: { ...inputs, examples: next },
      },
    });
  const fee = (minor: number) =>
    new Intl.NumberFormat(
      locale,
      currency
        ? { style: "currency", currency }
        : { minimumFractionDigits: scale },
    ).format(minor / 10 ** scale);
  return (
    <Stack gap="4">
      {examples.map((example, index) => {
        const patch = (next: Partial<ConfigurationExample>) =>
          save(
            examples.map((e, i) => (i === index ? { ...example, ...next } : e)),
          );
        // Members no input declares stay visible: such a case checks that the module refuses them.
        const extra = Object.keys(example.fields).filter(
          (name) => !inputs.fields.some((field) => field.name === name),
        );
        const result = results?.find((r) => r.id === example.id);
        return (
          <Card
            key={example.id}
            level={4}
            title={
              contentText(example.label, language, mainLocale) || example.id
            }
            actions={
              result && (
                <Badge tone={result.passed ? "positive" : "danger"}>
                  {b(result.passed ? "passed" : "failed")}
                </Badge>
              )
            }
          >
            <Stack gap="4">
              {result && (
                <dl aria-label={b("result")}>
                  <dt>{b("expected")}</dt>
                  <dd>
                    {result.expected === null
                      ? b("refused")
                      : fee(result.expected)}
                  </dd>
                  <dt>{b("observed")}</dt>
                  <dd>
                    {result.observed === null
                      ? [b("refused"), result.error].filter(Boolean).join(" · ")
                      : fee(result.observed)}
                  </dd>
                </dl>
              )}
              {result && !result.passed && (
                <Stack direction="row" wrap>
                  <Button
                    type="button"
                    onClick={() => patch({ expectedFeeMinor: result.observed })}
                  >
                    {b("adopt")}
                  </Button>
                </Stack>
              )}
              <LocalizedField
                label={b("title")}
                value={example.label}
                maxLength={2000}
                onChange={(label) => patch({ label: textMap(label) })}
              />
              {[
                ...inputs.fields.map((field) => ({
                  name: field.name,
                  kind: field.kind as string,
                  label: contentText(field.label, language, mainLocale),
                })),
                ...extra.map((name) => ({ name, kind: "json", label: name })),
              ].map(({ name, kind, label }) => (
                <ValueField
                  key={name}
                  label={label || name}
                  kind={kind}
                  value={example.fields[name]}
                  onChange={(value) => {
                    const { [name]: _, ...rest } = example.fields;
                    patch({
                      fields:
                        value === undefined ? rest : { ...rest, [name]: value },
                    });
                  }}
                />
              ))}
              <AmountField
                label={b("recordFee")}
                minor={example.materialFeeMinor}
                scale={scale}
                onChange={(materialFeeMinor) => patch({ materialFeeMinor })}
              />
              <fieldset>
                <legend>{b("expected")}</legend>
                <Stack gap="4">
                  <Checkbox
                    label={b("refuses")}
                    checked={example.expectedFeeMinor === null}
                    onChange={(e) =>
                      patch({ expectedFeeMinor: e.target.checked ? null : 0 })
                    }
                  />
                  {example.expectedFeeMinor !== null && (
                    <AmountField
                      label={b("fee")}
                      minor={example.expectedFeeMinor}
                      scale={scale}
                      onChange={(expectedFeeMinor) =>
                        patch({ expectedFeeMinor })
                      }
                    />
                  )}
                </Stack>
              </fieldset>
              <Stack direction="row" wrap>
                <Button
                  type="button"
                  onClick={() => save(examples.filter((_, i) => i !== index))}
                >
                  {b("removeSituation")}
                </Button>
              </Stack>
            </Stack>
          </Card>
        );
      })}
      <Button
        type="button"
        disabled={examples.length >= maxExamples}
        onClick={() =>
          save([...examples, newConfigurationExample(configuration)])
        }
      >
        {b("addSituation")}
      </Button>
    </Stack>
  );
}
