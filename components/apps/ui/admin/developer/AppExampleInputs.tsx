/** Input controls of test situations: exact amounts, a currency code, a typed value and a JSON object that keeps its last valid state. */
import { useEffect, useState } from "react";
import { Field, TextArea, TextInput } from "../../../../../frontend/src/kit/ui";
import { valueOf, valueText } from "./app-examples";
/** Text a person types while the draft holds the last value it stands for. */
function useTyped<T>(
  value: T,
  show: (value: T) => string,
  read: (text: string) => { value: T } | undefined,
  onChange: (value: T) => void,
) {
  const [text, setText] = useState(() => show(value));
  const same = (other: T) => JSON.stringify(other) === JSON.stringify(value);
  const parsed = read(text);
  useEffect(() => {
    if (!parsed || !same(parsed.value)) setText(show(value));
  }, [JSON.stringify(value)]);
  return {
    text,
    valid: !!parsed,
    type: (next: string) => {
      setText(next);
      const meant = read(next);
      if (meant && !same(meant.value)) onChange(meant.value);
    },
  };
}
/** An amount in the major unit of its currency; the draft keeps exact minor units. */
export function AmountField({
  label,
  minor,
  scale,
  onChange,
}: {
  label: string;
  minor: number;
  scale: number;
  onChange: (minor: number) => void;
}) {
  const unit = 10 ** scale;
  const typed = useTyped(
    minor,
    (value) => (value / unit).toFixed(scale),
    (text) => {
      const value = Math.round(Number(text) * unit);
      return text.trim() && Number.isSafeInteger(value) ? { value } : undefined;
    },
    onChange,
  );
  return (
    <Field label={label}>
      <TextInput
        inputMode="decimal"
        value={typed.text}
        aria-invalid={!typed.valid}
        onChange={(e) => typed.type(e.target.value.replace(",", "."))}
      />
    </Field>
  );
}
export function CurrencyField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (currency: string) => void;
}) {
  const typed = useTyped(
    value,
    (code) => code,
    (text) => (/^[A-Z]{3}$/.test(text) ? { value: text } : undefined),
    onChange,
  );
  return (
    <Field label={label}>
      <TextInput
        maxLength={3}
        value={typed.text}
        aria-invalid={!typed.valid}
        onChange={(e) => typed.type(e.target.value.toUpperCase())}
      />
    </Field>
  );
}
/** One member of a situation or record. A wrong type is allowed on purpose: a module must refuse it. */
export function ValueField({
  label,
  kind,
  value,
  onChange,
}: {
  label: string;
  kind: string;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const typed = useTyped<unknown>(
    value,
    (known) => valueText(known, kind),
    (text) => ({ value: valueOf(text, kind) }),
    onChange,
  );
  return (
    <Field label={label}>
      <TextInput
        value={typed.text}
        onChange={(e) => typed.type(e.target.value)}
      />
    </Field>
  );
}
export function ObjectField({
  label,
  hint,
  invalid,
  value,
  onChange,
}: {
  label: string;
  hint: string;
  invalid: string;
  value: Record<string, unknown>;
  onChange: (value: Record<string, unknown>) => void;
}) {
  const typed = useTyped(
    value,
    (known) => JSON.stringify(known, null, 2),
    (text) => {
      try {
        const parsed: unknown = JSON.parse(text);
        return parsed && typeof parsed === "object" && !Array.isArray(parsed)
          ? { value: parsed as Record<string, unknown> }
          : undefined;
      } catch {
        return undefined;
      }
    },
    onChange,
  );
  return (
    <Field label={label} hint={hint} error={typed.valid ? undefined : invalid}>
      <TextArea
        rows={6}
        spellCheck={false}
        maxLength={8192}
        value={typed.text}
        onChange={(e) => typed.type(e.target.value)}
      />
    </Field>
  );
}
