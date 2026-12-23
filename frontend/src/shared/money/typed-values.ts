/** What a person types into a form field and the exact number behind it: amounts in minor units and local moments. */

/** An amount as a form field shows it. */
export const typedAmount = (minor: number, digits: number) =>
  (minor / 10 ** digits).toFixed(digits);

/** An exact amount in the minor unit; more digits than the currency has are refused, not rounded. */
export function minorAmount(text: string, digits: number): number | undefined {
  const typed = text.trim().replace(",", ".");
  if (!/^\d{1,13}(\.\d+)?$/.test(typed)) return;
  const [whole, fraction = ""] = typed.split(".");
  if (fraction.length > digits) return;
  const minor = Number(whole + fraction.padEnd(digits, "0"));
  return Number.isSafeInteger(minor) ? minor : undefined;
}

/** The local time of a moment in the form a date and time input takes. */
export function localTime(seconds: number) {
  const at = new Date(seconds * 1000);
  return new Date(at.getTime() - at.getTimezoneOffset() * 60_000)
    .toISOString()
    .slice(0, 16);
}
