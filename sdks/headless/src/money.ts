/** Unit-exact formatting for minor units and quantities without performing client pricing math. */

const DEFAULT_ISO_DECIMALS = 2;
const ZERO_DECIMAL_UNITS = new Set(["JPY", "KRW", "VND", "CLP", "slot", "seat", "unit", "device"]);

export function formatMinorUnits(
  amountMinor: number,
  unit: string,
  locale = "en-US",
): string {
  const safeMinor = Number.isFinite(amountMinor) ? Math.trunc(amountMinor) : 0;
  const upper = unit.trim().toUpperCase();
  if (/^[A-Z]{3}$/.test(upper)) {
    const decimals = ZERO_DECIMAL_UNITS.has(upper) ? 0 : DEFAULT_ISO_DECIMALS;
    try {
      return new Intl.NumberFormat(locale, {
        style: "currency",
        currency: upper,
        minimumFractionDigits: decimals,
        maximumFractionDigits: decimals,
      }).format(decimals === 0 ? safeMinor : safeMinor / 10 ** decimals);
    } catch {
      return `${safeMinor} ${upper}`;
    }
  }
  return `${safeMinor} ${unit}`;
}
