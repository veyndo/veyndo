/** Amounts, days and moments of a simulated year in the language of the screen. A sandbox counts its days in UTC. */
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import { useYearName, useYearText } from "./year-i18n";
import type { Figure, YearOffer } from "./year-types";

export type Money = { currency: string; scale: number };

export function useYearFormat() {
  const { locale } = useLocale();
  const t = useYearText();
  const word = useYearName();
  const write = (options: Intl.DateTimeFormatOptions) => {
    const format = new Intl.DateTimeFormat(locale, {
      timeZone: "UTC",
      ...options,
    });
    return (seconds: number) => format.format(new Date(seconds * 1_000));
  };
  const day = write({ dateStyle: "medium" });
  const moment = write({ dateStyle: "medium", timeStyle: "short" });
  const number = (value: number) => new Intl.NumberFormat(locale).format(value);
  const amount = ({ currency, scale }: Money, minor: number) =>
    new Intl.NumberFormat(locale, { style: "currency", currency }).format(
      minor / 10 ** scale,
    );
  /** The value of a figure in its own unit. */
  const value = (money: Money, unit: Figure["unit"], amountOrCount: number) => {
    if (unit === "minor") return amount(money, amountOrCount);
    if (unit === "permille")
      return new Intl.NumberFormat(locale, {
        style: "percent",
        maximumFractionDigits: 1,
      }).format(amountOrCount / 1_000);
    return number(amountOrCount);
  };
  /** What an assumption counts. */
  const measure = (unit: string, offer?: YearOffer) => {
    if (unit === "days") return t("daysUnit");
    if (unit === "unitsPerDay")
      return t("unitsPerDay", { unit: offer?.usage?.unit ?? t("meterUnit") });
    return word(unit);
  };
  return { day, moment, number, amount, value, measure };
}

/** The first second of a day written as `2031-01-20`. */
export const startOf = (date: string) => Date.parse(`${date}T00:00:00Z`) / 1000;
/** The day of a moment, written as `2031-01-20`. */
export const dateOf = (seconds: number) =>
  new Date(seconds * 1_000).toISOString().slice(0, 10);
