/** Exact display of minor-unit amounts: the currency's own scale, no floating-point division. */
export function formatMinor(
  locale: string,
  minor: number,
  currency: string,
  scale: number,
) {
  const digits = Math.max(0, Math.min(4, Math.trunc(scale)));
  const negative = minor < 0;
  const units = BigInt(Math.abs(Math.trunc(minor)));
  const unit = 10n ** BigInt(digits);
  const whole = units / unit;
  const fraction = (units % unit).toString().padStart(digits, "0");
  const formatter = new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
  // Format a value with the same digits, then put the exact integer and fraction in.
  return formatter
    .formatToParts(negative ? -1 : 1)
    .map((part) => {
      if (part.type === "integer")
        return new Intl.NumberFormat(locale).format(whole);
      if (part.type === "fraction") return fraction;
      return part.value;
    })
    .join("");
}

/** The decimal text of a minor amount for an input field (`1999`, 2 → `19.99`). */
export function minorToDecimal(minor: number, scale: number) {
  const digits = Math.max(0, Math.min(4, Math.trunc(scale)));
  const text = Math.abs(Math.trunc(minor))
    .toString()
    .padStart(digits + 1, "0");
  const sign = minor < 0 ? "-" : "";
  return digits
    ? `${sign}${text.slice(0, -digits)}.${text.slice(-digits)}`
    : `${sign}${text}`;
}
