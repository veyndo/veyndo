/** Fields for shop-specific values: a named input shows its name, anything else stays an editable value. */
import type { ReactNode } from "react";
import { parseInput } from "./shop-inputs";
import { useShopInputText } from "./shop-inputs-i18n";
/** What a value is called: the name of an input, or the value itself. */
export const shownValue = (value: string) => parseInput(value)?.name ?? value;
/** The caption of a field. Around a named input it is no label, so a click on the caption never replaces the name. */
export function ValueCaption({
  value,
  children,
}: {
  value: unknown;
  children: ReactNode;
}) {
  const named = Array.isArray(value)
    ? value.some(parseInput)
    : parseInput(value);
  return named ? (
    <div className="vy-field">{children}</div>
  ) : (
    <label>{children}</label>
  );
}
/** One value; a named input is replaced as a whole. */
export default function ShopValue({
  value,
  onReplace,
  children,
}: {
  value: unknown;
  onReplace: () => void;
  children: ReactNode;
}) {
  const { t, kindName } = useShopInputText();
  const input = parseInput(value);
  if (!input) return children;
  return (
    <span className="rule-tokens">
      <button
        type="button"
        title={t("replace", input.name)}
        onClick={onReplace}
      >
        {input.name} · {kindName(input.kind)} ×
      </button>
    </span>
  );
}
/** Several ids: the named ones as removable names, the others as text. */
export function ShopValueList({
  label,
  values,
  onChange,
}: {
  label: string;
  values: string[];
  onChange: (values: string[]) => void;
}) {
  const named = values.filter(parseInput);
  return (
    <>
      {named.map((value) => (
        <ShopValue
          key={value}
          value={value}
          onReplace={() => onChange(values.filter((other) => other !== value))}
        >
          {null}
        </ShopValue>
      ))}
      <input
        aria-label={label}
        value={values.filter((value) => !parseInput(value)).join(", ")}
        onChange={(event) =>
          onChange([
            ...named,
            ...event.target.value
              .split(",")
              .map((value) => value.trim())
              .filter(Boolean),
          ])
        }
      />
    </>
  );
}
