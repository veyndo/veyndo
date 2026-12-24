/** Decimals, percentages, file sizes and durations in the number format of the interface language; what nobody measured is a dash. */
import { useLocale } from "./i18n";

type Measured = number | null | undefined;

const BYTE_UNITS = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];
const SPANS = [
  ["day", 86_400],
  ["hour", 3_600],
  ["minute", 60],
  ["second", 1],
] as const;

export function measures(locale: string) {
  const write = (value: Measured, options: Intl.NumberFormatOptions) =>
    typeof value === "number" && Number.isFinite(value)
      ? new Intl.NumberFormat(locale, options).format(value)
      : "—";
  /** A number with exactly so many decimals. */
  const decimal = (value: Measured, digits: number) =>
    write(value, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
  return {
    decimal,
    /** A measured share of one, with a decimal; one below a percent keeps two. */
    share: (value: Measured) => {
      const digits = Math.abs(value ?? 0) < 0.01 ? 2 : 1;
      return write(value, {
        style: "percent",
        minimumFractionDigits: digits,
        maximumFractionDigits: digits,
      });
    },
    /** A rate somebody stated in percent, such as a tax rate, with the decimals it has. */
    rate: (percent: Measured) =>
      write(typeof percent === "number" ? percent / 100 : percent, {
        style: "percent",
        maximumFractionDigits: 3,
      }),
    /** Bytes in the largest unit that leaves a whole number, 1024 to the next one. */
    fileSize: (bytes: Measured) => {
      let size = bytes ?? NaN,
        unit = 0;
      while (Math.abs(size) >= 1024 && unit < BYTE_UNITS.length - 1) {
        size /= 1024;
        unit++;
      }
      return write(size, {
        style: "unit",
        unit: BYTE_UNITS[unit],
        minimumFractionDigits: unit ? 1 : 0,
        maximumFractionDigits: unit ? 1 : 0,
      });
    },
    /** Milliseconds, with as many decimals as the measurement has. */
    milliseconds: (value: Measured, digits = 0) => {
      const written = decimal(value, digits);
      return written === "—" ? written : `${written} ms`;
    },
    /** A stated number of seconds written out in the largest unit that leaves a whole number, such as 90 minutes or 2 hours. */
    span: (seconds: number) => {
      const [unit, size] = SPANS.find(([, size]) => seconds % size === 0) ?? [
        "second",
        1,
      ];
      return write(seconds / size, {
        style: "unit",
        unit,
        unitDisplay: "long",
      });
    },
    /** Seconds as s, min, h or d. */
    duration: (seconds: Measured) => {
      if (typeof seconds !== "number" || !Number.isFinite(seconds)) return "—";
      if (seconds < 60) return `${decimal(seconds, 0)} s`;
      if (seconds < 3600) return `${decimal(seconds / 60, 0)} min`;
      if (seconds < 86400) return `${decimal(seconds / 3600, 1)} h`;
      return `${decimal(seconds / 86400, 1)} d`;
    },
  };
}
export const useMeasures = () => measures(useLocale().locale);
