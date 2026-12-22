/** Typed product configuration beside the commerce module: library model, shopper inputs, default record and the isolated surcharge module. */
import { useState } from "react";
import {
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import type { InputField } from "../../../../../frontend/src/shared/apps/configuration-types";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import type { LocalizedText } from "../../../../../frontend/src/shared/i18n/content-language";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useAppBenchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import { useAppStudioText } from "../../../../../frontend/src/shared/i18n/app-studio-i18n";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { textMap } from "./app-model";
import { currencyScale } from "./app-examples";
import { AmountField, CurrencyField, ValueField } from "./AppExampleInputs";
import {
  addInput,
  changeKind,
  chooseLibrary,
  disableConfiguration,
  enableConfiguration,
  firstInputs,
  inputKind,
  isName,
  libraries,
  maxInputs,
  priceFields,
  removeInput,
  renameInput,
  type InputKind,
  type Inputs,
} from "./app-configuration";
export default function AppConfigurationModule({
  manifest,
  onChange,
}: {
  manifest: Manifest;
  onChange: (m: Manifest) => void;
}) {
  const b = useAppBenchText(),
    { a } = useAppStudioText(),
    { language, mainLocale } = useContentLanguage();
  const c = manifest.configuration,
    models = libraries(manifest),
    entity = manifest.entities.find((e) => e.name === c?.entity);
  const title = (label: LocalizedText, name: string) =>
    contentText(label, language, mainLocale) || name;
  const patch = (next: Partial<NonNullable<typeof c>>) =>
    c && onChange({ ...manifest, configuration: { ...c, ...next } });
  const saveInputs = (inputs: Inputs) =>
    patch({
      inputs,
      // The old single input name stays valid for readers of the first contract.
      inputField: inputs.fields.some((f) => f.name === c?.inputField)
        ? c?.inputField
        : (inputs.fields[0]?.name ?? c?.inputField),
    });
  const scale = c?.currency ? currencyScale(c.currency) : 2;
  return (
    <section className="app-model-card">
      <header>
        <h2>{b("moduleTitle")}</h2>
      </header>
      <p>{b("moduleHint")}</p>
      <Checkbox
        label={b("enableModule")}
        checked={!!c}
        disabled={!c && !models.length}
        onChange={(e) =>
          onChange(
            e.target.checked
              ? enableConfiguration(manifest)
              : disableConfiguration(manifest),
          )
        }
      />
      {!c && !models.length && <p>{b("moduleNeedsModel")}</p>}
      {c && (
        <Stack gap="4">
          <Field label={b("library")}>
            <Select
              value={c.entity}
              onChange={(e) =>
                onChange(chooseLibrary(manifest, e.target.value))
              }
            >
              {models.map((model) => (
                <option key={model.name} value={model.name}>
                  {title(model.label, model.name)}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={b("priceField")}>
            <Select
              value={c.priceField}
              onChange={(e) => patch({ priceField: e.target.value })}
            >
              {priceFields(entity).map((field) => (
                <option key={field.name} value={field.name}>
                  {title(field.label, field.name)}
                </option>
              ))}
            </Select>
          </Field>
          <CurrencyField
            label={b("currency")}
            value={c.currency ?? ""}
            onChange={(currency) => patch({ currency })}
          />
          <LocalizedField
            label={b("label")}
            value={c.label}
            maxLength={100}
            onChange={(label) => patch({ label: textMap(label) })}
          />
          <LocalizedField
            label={b("hint")}
            value={c.hint}
            maxLength={500}
            multiline
            onChange={(hint) => patch({ hint: textMap(hint) })}
          />
          <Card level={3} title={b("defaultRecord")}>
            <Field label={a("id")}>
              <TextInput
                maxLength={100}
                value={c.record ?? ""}
                onChange={(e) => patch({ record: e.target.value })}
              />
            </Field>
            {entity?.fields.map((field) => {
              const value = c.defaultFields?.[field.name];
              const set = (next: unknown) => {
                const { [field.name]: _, ...rest } = c.defaultFields ?? {};
                patch({
                  defaultFields:
                    next === undefined ? rest : { ...rest, [field.name]: next },
                });
              };
              const label = title(field.label, field.name);
              if (field.name === c.priceField)
                return (
                  <AmountField
                    key={field.name}
                    label={label}
                    minor={typeof value === "number" ? value : 0}
                    scale={scale}
                    onChange={set}
                  />
                );
              return field.translatable ? (
                <LocalizedField
                  key={field.name}
                  label={label}
                  value={(value ?? {}) as LocalizedText}
                  onChange={(text) => set(textMap(text))}
                />
              ) : (
                <ValueField
                  key={field.name}
                  label={label}
                  kind={field.kind}
                  value={value}
                  onChange={set}
                />
              );
            })}
          </Card>
          {c.inputs ? (
            <InputEditor
              inputs={c.inputs}
              library={c.entity}
              onChange={saveInputs}
            />
          ) : (
            <Notice
              action={
                <Button type="button" onClick={() => saveInputs(firstInputs())}>
                  {b("declareInputs")}
                </Button>
              }
            >
              {b("reviewedModule")}
            </Notice>
          )}
          <Field label={b("source")} hint={b("sourceHint")}>
            <TextArea
              className="app-source"
              spellCheck={false}
              rows={18}
              maxLength={32768}
              value={c.wasmSource ?? ""}
              onChange={(e) => patch({ wasmSource: e.target.value })}
            />
          </Field>
        </Stack>
      )}
    </section>
  );
}
function InputEditor({
  inputs,
  library,
  onChange,
}: {
  inputs: Inputs;
  library: string;
  onChange: (inputs: Inputs) => void;
}) {
  const b = useAppBenchText(),
    { language, mainLocale } = useContentLanguage();
  const words = {
    integer: "integer",
    boolean: "boolean",
    string: "string",
    library: "libraryChoice",
  } as const;
  return (
    <Card level={3} title={b("inputs")}>
      {inputs.fields.map((field, index) => {
        const kind = inputKind(inputs, field),
          position = inputs.arguments.indexOf(field.name);
        const patch = (next: Partial<InputField>) =>
          onChange({
            ...inputs,
            fields: inputs.fields.map((f, i) =>
              i === index ? { ...field, ...next } : f,
            ),
          });
        const bound = (key: "minimum" | "maximum") => (
          <ValueField
            label={b(key)}
            kind="integer"
            value={field.validation?.[key]}
            onChange={(value) => {
              const { [key]: _, ...rest } = field.validation ?? {};
              patch({
                validation: Number.isSafeInteger(value)
                  ? { ...rest, [key]: value as number }
                  : rest,
              });
            }}
          />
        );
        return (
          <Card
            key={index}
            level={4}
            title={contentText(field.label, language, mainLocale) || field.name}
            actions={
              <Button
                type="button"
                disabled={inputs.fields.length < 2}
                onClick={() => onChange(removeInput(inputs, field.name))}
              >
                {b("removeInput")}
              </Button>
            }
          >
            <LocalizedField
              label={b("inputLabel")}
              value={field.label}
              maxLength={100}
              onChange={(label) => patch({ label: textMap(label) })}
            />
            <InputName
              name={field.name}
              taken={inputs.fields.map((f) => f.name)}
              onChange={(name) =>
                onChange(renameInput(inputs, field.name, name))
              }
            />
            <Field label={b("inputKind")}>
              <Select
                value={kind}
                onChange={(e) =>
                  onChange(
                    changeKind(
                      inputs,
                      field,
                      e.target.value as InputKind,
                      library,
                    ),
                  )
                }
              >
                {(["integer", "boolean", "string", "library"] as const)
                  .filter(
                    (k) =>
                      k !== "library" ||
                      kind === "library" ||
                      !inputs.recordField,
                  )
                  .map((k) => (
                    <option key={k} value={k}>
                      {b(words[k])}
                    </option>
                  ))}
              </Select>
            </Field>
            {kind === "integer" && (
              <>
                {bound("minimum")}
                {bound("maximum")}
              </>
            )}
            {(kind === "integer" || kind === "boolean") && (
              <Checkbox
                label={
                  position < 0
                    ? b("argument")
                    : b("argumentAt").replace("{number}", String(position + 1))
                }
                checked={position >= 0}
                onChange={(e) =>
                  onChange({
                    ...inputs,
                    arguments: e.target.checked
                      ? [...inputs.arguments, field.name]
                      : inputs.arguments.filter((n) => n !== field.name),
                  })
                }
              />
            )}
          </Card>
        );
      })}
      <Button
        type="button"
        disabled={inputs.fields.length >= maxInputs}
        onClick={() => onChange(addInput(inputs))}
      >
        {b("addInput")}
      </Button>
    </Card>
  );
}
/** The technical name changes only to a free, valid one; other text waits in the box. */
function InputName({
  name,
  taken,
  onChange,
}: {
  name: string;
  taken: string[];
  onChange: (name: string) => void;
}) {
  const b = useAppBenchText(),
    { a } = useAppStudioText(),
    [draft, setDraft] = useState<string>();
  const text = draft ?? name,
    valid = text === name || (isName(text) && !taken.includes(text));
  return (
    <Field label={a("id")} error={valid ? undefined : b("inputName")}>
      <TextInput
        maxLength={32}
        value={text}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => {
          if (valid && text !== name) onChange(text);
          if (valid) setDraft(undefined);
        }}
      />
    </Field>
  );
}
