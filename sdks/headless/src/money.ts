/** Unit-exact formatting for minor units and quantities without performing client pricing math. */

let known: Set<string> | undefined;

/** Whether a unit is an ISO 4217 currency. Units of measure such as kWh or day also have three letters and are none. */
export function isCurrency(unit: string): boolean {
  known ??= new Set(Intl.supportedValuesOf("currency"));
  return known.has(unit.trim().toUpperCase());
}

/** Decimals of an ISO 4217 currency as the runtime's own currency data states them (EUR 2, JPY 0, KWD 3). */
export function currencyDecimals(currency: string): number {
  return (
    new Intl.NumberFormat("en", { style: "currency", currency }).resolvedOptions().maximumFractionDigits ?? 2
  );
}

export function formatMinorUnits(
  amountMinor: number,
  unit: string,
  locale = "en-US",
): string {
  const safeMinor = Number.isFinite(amountMinor) ? Math.trunc(amountMinor) : 0;
  if (!isCurrency(unit)) return `${safeMinor} ${unit}`;
  const currency = unit.trim().toUpperCase();
  return new Intl.NumberFormat(locale, { style: "currency", currency }).format(
    safeMinor / 10 ** currencyDecimals(currency),
  );
}
