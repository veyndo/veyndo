/** Editable situations of a commerce hook: cart, expected decision and the decision the component really gave. */
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import { useAppBenchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import { useAppCapabilityText } from "../../../../../frontend/src/shared/i18n/app-capability-i18n";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { textMap } from "./app-model";
import {
  maxExamples,
  newCommerceExample,
  withCurrency,
  type CommerceExample,
  type CommerceResult,
  type Decision,
} from "./app-examples";
import { AmountField, CurrencyField, ObjectField } from "./AppExampleInputs";
export default function AppCommerceExamples({
  manifest,
  results,
  onChange,
}: {
  manifest: Manifest;
  results: CommerceResult[] | undefined;
  onChange: (m: Manifest) => void;
}) {
  const b = useAppBenchText(),
    t = useAppCapabilityText(),
    { locale } = useLocale(),
    { language, mainLocale } = useContentLanguage();
  const hooks = manifest.commerceHooks?.hooks ?? [],
    examples = manifest.capability?.examples ?? [];
  const save = (next: CommerceExample[]) =>
    onChange({
      ...manifest,
      capability: {
        version: 1,
        intent: {},
        assumptions: [],
        ...manifest.capability,
        examples: next,
      },
    });
  const decision = (v: Decision) =>
    [
      new Intl.NumberFormat(locale, {
        style: "currency",
        currency: v.adjustment.currency,
        minimumFractionDigits: v.adjustment.scale,
        maximumFractionDigits: v.adjustment.scale,
      }).format(v.adjustment.minor / 10 ** v.adjustment.scale),
      b(v.accepted ? "accepted" : "refused"),
      v.reasonCode,
    ]
      .filter(Boolean)
      .join(" · ");
  if (!hooks.length && !examples.length) return null;
  return (
    <Stack gap="4">
      {examples.map((example, index) => {
        const patch = (next: CommerceExample) =>
          save(examples.map((e, i) => (i === index ? next : e)));
        const expect = (next: Partial<Decision>) =>
          patch({ ...example, expected: { ...example.expected, ...next } });
        const { subtotal, ...data } = example.snapshot,
          result = results?.find((r) => r.id === example.id);
        const observed = result?.observed;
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
                <dl className="app-facts" aria-label={b("result")}>
                  <dt>{b("expected")}</dt>
                  <dd>{decision(result.expected)}</dd>
                  <dt>{b("observed")}</dt>
                  <dd>
                    {observed
                      ? decision(observed)
                      : b("noAnswer").replace("{reason}", result.error ?? "")}
                  </dd>
                </dl>
              )}
              {observed && !result.passed && (
                <Stack direction="row" wrap>
                  <Button
                    type="button"
                    onClick={() => patch({ ...example, expected: observed })}
                  >
                    {b("adopt")}
                  </Button>
                </Stack>
              )}
              <LocalizedField
                label={b("title")}
                value={example.label}
                maxLength={2000}
                onChange={(label) =>
                  patch({ ...example, label: textMap(label) })
                }
              />
              <Field label={b("decision")}>
                <Select
                  value={example.hook}
                  onChange={(e) =>
                    patch({
                      ...example,
                      hook: e.target.value as CommerceExample["hook"],
                    })
                  }
                >
                  {[...new Set([...hooks, example.hook])].map((hook) => (
                    <option key={hook} value={hook}>
                      {t(hook)}
                    </option>
                  ))}
                </Select>
              </Field>
              <AmountField
                label={b("subtotal")}
                minor={subtotal.minor}
                scale={subtotal.scale}
                onChange={(minor) =>
                  patch({
                    ...example,
                    snapshot: { ...data, subtotal: { ...subtotal, minor } },
                  })
                }
              />
              <CurrencyField
                label={b("currency")}
                value={subtotal.currency}
                onChange={(currency) => patch(withCurrency(example, currency))}
              />
              <details>
                <summary>{b("moreData")}</summary>
                <ObjectField
                  label={b("moreData")}
                  hint={b("moreDataHint")}
                  invalid={b("invalidData")}
                  value={{ ...data, context: example.context }}
                  onChange={({ context, ...rest }) =>
                    patch({
                      ...example,
                      snapshot: { ...rest, subtotal },
                      context: (context ?? {}) as Record<string, unknown>,
                    })
                  }
                />
              </details>
              <Card
                as="div"
                role="group"
                aria-label={b("expected")}
                level={4}
                title={b("expected")}
              >
                <Stack gap="4">
                  <AmountField
                    label={b("adjustment")}
                    minor={example.expected.adjustment.minor}
                    scale={example.expected.adjustment.scale}
                    onChange={(minor) =>
                      expect({
                        adjustment: { ...example.expected.adjustment, minor },
                      })
                    }
                  />
                  <Checkbox
                    label={b("accepts")}
                    checked={example.expected.accepted}
                    onChange={(e) => expect({ accepted: e.target.checked })}
                  />
                  <Field label={b("reason")}>
                    <TextInput
                      maxLength={100}
                      value={example.expected.reasonCode}
                      onChange={(e) =>
                        expect({
                          reasonCode: e.target.value.replace(
                            /[^A-Za-z0-9_]/g,
                            "",
                          ),
                        })
                      }
                    />
                  </Field>
                </Stack>
              </Card>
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
      <Stack direction="row">
        <Button
          type="button"
          disabled={!hooks.length || examples.length >= maxExamples}
          onClick={() =>
            save([
              ...examples,
              newCommerceExample(
                hooks[0],
                examples.map((e) => e.id),
              ),
            ])
          }
        >
          {b("addSituation")}
        </Button>
      </Stack>
    </Stack>
  );
}
