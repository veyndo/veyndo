/** One question about the agreement behind an order: operators and value follow the kind of the field the server declares. */
import { Field, Select, TextInput } from "../../../../../frontend/src/kit/ui";
import { useConnectedText } from "../../../../../frontend/src/shared/i18n/connected-i18n";
import {
  obligationSteps,
  rentalStates,
  useAgreementText,
} from "./agreement-i18n";
export type FieldKind = {
  kind: "yesNo" | "number" | "text" | "steps" | "rentalStates";
  operators: string[];
};
/** The comparison a field starts with. */
export const firstQuestion = ({ kind, operators }: FieldKind) => ({
  operator: operators[0],
  value:
    kind === "yesNo"
      ? true
      : kind === "number"
        ? 0
        : kind === "steps"
          ? obligationSteps[0]
          : kind === "rentalStates"
            ? rentalStates[0]
            : "",
});
export default function AgreementField({
  field,
  operator,
  value,
  onChange,
}: {
  field: FieldKind;
  operator: string;
  value: unknown;
  onChange: (next: { operator: string; value: unknown }) => void;
}) {
  const t = useAgreementText();
  const { x } = useConnectedText();
  const choices =
    field.kind === "steps"
      ? obligationSteps
      : field.kind === "rentalStates"
        ? rentalStates
        : undefined;
  const set = (next: unknown) => onChange({ operator, value: next });
  return (
    <>
      <Field label={x("operator")}>
        <Select
          value={operator}
          onChange={(e) => onChange({ operator: e.target.value, value })}
        >
          {field.operators.map((op) => (
            <option key={op} value={op}>
              {(choices && t(op)) ?? op}
            </option>
          ))}
        </Select>
      </Field>
      {operator !== "empty" && (
        <Field label={x("value")}>
          {field.kind === "yesNo" ? (
            <Select
              value={String(value)}
              onChange={(e) => set(e.target.value === "true")}
            >
              <option value="true">{t("yes")}</option>
              <option value="false">{t("no")}</option>
            </Select>
          ) : choices ? (
            <Select value={String(value)} onChange={(e) => set(e.target.value)}>
              {!choices.includes(String(value)) && (
                <option value={String(value)}>
                  {value ? String(value) : t("choose")}
                </option>
              )}
              {choices.map((choice) => (
                <option key={choice} value={choice}>
                  {t(choice) ?? choice}
                </option>
              ))}
            </Select>
          ) : (
            <TextInput
              type={field.kind === "number" ? "number" : "text"}
              value={String(value ?? "")}
              onChange={(e) =>
                set(
                  field.kind === "number"
                    ? Number(e.target.value)
                    : e.target.value,
                )
              }
            />
          )}
        </Field>
      )}
      <p className="muted">{t("onlyInFlows")}</p>
    </>
  );
}
