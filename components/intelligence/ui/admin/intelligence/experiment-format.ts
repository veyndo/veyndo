/** Amounts, shares and days of goals and experiments in the reader's locale; the server sends minor units and basis points. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
export function useExperimentFormat() {
  const { locale, number } = useLocale();
  return {
    money: (minor: number, currency: string, scale: number) => {
      const amount = minor / 10 ** scale;
      try {
        return new Intl.NumberFormat(locale, {
          style: "currency",
          currency,
          minimumFractionDigits: scale,
          maximumFractionDigits: scale,
        }).format(amount);
      } catch {
        return `${amount.toFixed(scale)} ${currency}`;
      }
    },
    /** The decimal places of a currency the server did not send a scale for. */
    digits: (currency: string) => {
      try {
        return (
          new Intl.NumberFormat("en", {
            style: "currency",
            currency,
          }).resolvedOptions().maximumFractionDigits ?? 2
        );
      } catch {
        return 2;
      }
    },
    percent: (bps: number) =>
      new Intl.NumberFormat(locale, {
        style: "percent",
        maximumFractionDigits: 2,
      }).format(bps / 10_000),
    day: (iso: string) =>
      new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(
        new Date(iso),
      ),
    number,
  };
}
