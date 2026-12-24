/** Unit-exact formatting for minor units and quantities without performing client pricing math. */

let known: Set<string> | undefined;

/** Whether a unit is an ISO 4217 currency. Units of measure such as kWh or day also have three letters and are none. */
export function isCurrency(unit: string): boolean {
  known ??= new Set(Intl.supportedValuesOf("currency"));
  return known.has(unit.trim().toUpperCase());
}

/** Currencies whose minor unit is not a hundredth, as the server counts them (`minor_digits` of the kernel). */
const MINOR_DIGITS: Record<number, string> = {
  0: "BIF CLP DJF GNF JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF",
  3: "BHD IQD JOD KWD LYD OMR TND",
  4: "CLF UYW",
};

/** The digits between the minor and the major unit of a currency (EUR 2, JPY 0, KWD 3), as the server counts them. */
export function currencyDecimals(currency: string): number {
  const code = currency.trim().toUpperCase();
  const digits = Object.entries(MINOR_DIGITS).find(([, codes]) => codes.split(" ").includes(code));
  return digits ? Number(digits[0]) : 2;
}

export function formatMinorUnits(
  amountMinor: number,
  unit: string,
  locale = "en-US",
): string {
  const safeMinor = Number.isFinite(amountMinor) ? Math.trunc(amountMinor) : 0;
  if (!isCurrency(unit)) return `${safeMinor} ${unit}`;
  const currency = unit.trim().toUpperCase();
  const digits = currencyDecimals(currency);
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(safeMinor / 10 ** digits);
}
