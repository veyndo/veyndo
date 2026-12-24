/** Price rules a package brings along: each with its version, its frozen examples and what the rule really answered on the bench. */
import { Badge, Card, Stack } from "../../../../../frontend/src/kit/ui";
import { useAppBenchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import {
  currencyScale,
  type PriceResult,
  type PriceRule,
} from "./app-examples";
import { usePriceRulesText } from "./price-rules-i18n";

export default function AppPriceRules({
  rules,
  results,
}: {
  rules: PriceRule[] | undefined;
  results: PriceResult[] | undefined;
}) {
  const t = usePriceRulesText(),
    b = useAppBenchText(),
    { locale } = useLocale(),
    { rate } = useMeasures(),
    { language, mainLocale } = useContentLanguage();
  if (!rules?.length) return null;
  return (
    <Card title={t("title")} level={3}>
      <Stack gap="4">
        <p>{t("hint")}</p>
        {rules.map((rule) => (
          <Stack key={rule.name} gap="2">
            <Stack direction="row" align="center" gap="2" wrap>
              <strong>
                {contentText(rule.label, language, mainLocale) || rule.name}
              </strong>
              <Badge>{rule.version}</Badge>
            </Stack>
            <ul>
              {rule.examples.map(({ id, label, input, expected }) => {
                const money = (minor: number) =>
                  new Intl.NumberFormat(locale, {
                    style: "currency",
                    currency: input.currency,
                  }).format(minor / 10 ** currencyScale(input.currency));
                const answer = (decision: typeof expected) =>
                  decision.accepted
                    ? t("answer", {
                        total: money(decision.totalMinor),
                        tax: money(decision.taxMinor),
                      })
                    : t("refuses", { reason: decision.reasonCode });
                const result = results?.find(
                  (r) => r.id === `${rule.name}.${id}`,
                );
                return (
                  <li key={id}>
                    {contentText(label, language, mainLocale) || id}
                    {": "}
                    {t("case", {
                      quantity: String(input.quantity),
                      unit: money(input.unitMinor),
                      tax: rate(input.taxBps / 100),
                    })}
                    {" → "}
                    {answer(expected)}{" "}
                    {result && (
                      <Badge tone={result.passed ? "positive" : "danger"}>
                        {b(result.passed ? "passed" : "failed")}
                      </Badge>
                    )}
                    {result && !result.passed && (
                      <>
                        {" "}
                        {result.observed
                          ? answer(result.observed)
                          : b("noAnswer").replace(
                              "{reason}",
                              result.error ?? "",
                            )}
                      </>
                    )}
                  </li>
                );
              })}
            </ul>
          </Stack>
        ))}
      </Stack>
    </Card>
  );
}
