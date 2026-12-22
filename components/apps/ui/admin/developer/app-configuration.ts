/** Product configuration contract as pure manifest edits: enabling it with its slot and rights, inputs, their names and the library model. */
import type {
  Entity,
  Manifest,
} from "../../../../../frontend/src/shared/apps/native/types";
import type {
  ConfigurationContract,
  InputField,
} from "../../../../../frontend/src/shared/apps/configuration-types";
import { benchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import { freeName } from "./app-examples";
export type Inputs = NonNullable<ConfigurationContract["inputs"]>;
/** The server accepts one to eight inputs. */
export const maxInputs = 8;
export const isName = (name: string) => /^[a-z][a-z0-9_]{0,31}$/.test(name);
/** The surcharge must be a required whole number of the library model. */
export const priceFields = (entity?: Entity) =>
  entity?.fields.filter((f) => f.kind === "integer" && f.required) ?? [];
export const libraries = (manifest: Manifest) =>
  manifest.entities.filter((entity) => priceFields(entity).length > 0);
/** A module that charges the surcharge of the chosen record and accepts every declared value. */
const starter = `;; Returns the surcharge in minor units. A negative result refuses the input.
(module
  (func (export "validate_fee") (param $fee i64) (result i32)
    local.get $fee i64.const 0 i64.ge_s)
  (func (export "configuration_fee") (param $fee i64) (param $value i64) (result i64)
    local.get $fee))
`;
const newInput = (taken: string[]): InputField => ({
  name: freeName("input", taken),
  kind: "integer",
  label: benchText("inputLabel"),
  required: true,
  validation: { minimum: 0, maximum: 1000 },
});
const values = (entity: Entity) =>
  Object.fromEntries(
    entity.fields
      .filter((f) => f.required)
      .map((f) => [
        f.name,
        f.translatable
          ? { ...entity.label }
          : f.kind === "integer"
            ? 0
            : f.kind === "boolean"
              ? false
              : "",
      ]),
  );
export function firstInputs(): Inputs {
  const field = newInput([]);
  return { fields: [field], arguments: [field.name], examples: [] };
}
const slot = "product-configuration";
export function enableConfiguration(manifest: Manifest): Manifest {
  const entity = libraries(manifest)[0];
  if (!entity || manifest.configuration) return manifest;
  const inputs = firstInputs();
  return {
    ...manifest,
    permissions: [
      ...new Set([
        ...manifest.permissions,
        "data.read",
        "data.write",
        "storefront.slot",
      ]),
    ],
    slots: [
      ...manifest.slots.filter((s) => s.component !== slot),
      {
        location: "product.detail",
        component: slot,
        label: benchText("moduleTitle"),
      },
    ],
    configuration: {
      entity: entity.name,
      record: "default",
      priceField: priceFields(entity)[0].name,
      inputField: inputs.fields[0].name,
      wasmSource: starter,
      defaultFields: values(entity),
      label: benchText("moduleTitle"),
      hint: {},
      inputs,
    },
  };
}
/** Rights stay: records and other placements of the app may use them. */
export function disableConfiguration(manifest: Manifest): Manifest {
  const { configuration: _, ...rest } = manifest;
  return { ...rest, slots: rest.slots.filter((s) => s.component !== slot) };
}
/** Another library model brings its own surcharge field and default record. */
export function chooseLibrary(manifest: Manifest, name: string): Manifest {
  const c = manifest.configuration,
    entity = libraries(manifest).find((e) => e.name === name);
  if (!c || !entity) return manifest;
  return {
    ...manifest,
    configuration: {
      ...c,
      entity: name,
      priceField: priceFields(entity)[0].name,
      defaultFields: values(entity),
      inputs: c.inputs && {
        ...c.inputs,
        fields: c.inputs.fields.map((f) =>
          f.references ? { ...f, references: name } : f,
        ),
      },
    },
  };
}
export function addInput(inputs: Inputs): Inputs {
  const field = newInput(inputs.fields.map((f) => f.name));
  return { ...inputs, fields: [...inputs.fields, field] };
}
export function removeInput(inputs: Inputs, name: string): Inputs {
  const { recordField, ...rest } = inputs;
  return {
    ...rest,
    ...(recordField && recordField !== name ? { recordField } : {}),
    fields: inputs.fields.filter((f) => f.name !== name),
    arguments: inputs.arguments.filter((n) => n !== name),
    examples: inputs.examples?.map((example) => {
      const { [name]: _, ...fields } = example.fields;
      return { ...example, fields };
    }),
  };
}
/** The new name reaches the module arguments, the library choice and every situation. */
export function renameInput(inputs: Inputs, from: string, to: string): Inputs {
  if (!isName(to) || inputs.fields.some((f) => f.name === to)) return inputs;
  const name = (n: string) => (n === from ? to : n);
  return {
    ...inputs,
    ...(inputs.recordField ? { recordField: name(inputs.recordField) } : {}),
    fields: inputs.fields.map((f) => ({ ...f, name: name(f.name) })),
    arguments: inputs.arguments.map(name),
    examples: inputs.examples?.map((example) => ({
      ...example,
      fields: Object.fromEntries(
        Object.entries(example.fields).map(([key, v]) => [name(key), v]),
      ),
    })),
  };
}
export type InputKind = InputField["kind"] | "library";
export const inputKind = (inputs: Inputs, field: InputField): InputKind =>
  inputs.recordField === field.name ? "library" : field.kind;
/** Text and library choices never reach the module; numbers and yes/no values do when they are passed on. */
export function changeKind(
  inputs: Inputs,
  field: InputField,
  kind: InputKind,
  library: string,
): Inputs {
  const { recordField, ...rest } = inputs;
  const next: InputField = {
    name: field.name,
    label: field.label,
    required: true,
    kind: kind === "library" ? "string" : kind,
    ...(kind === "library" ? { references: library } : {}),
    ...(kind === "integer"
      ? { validation: { minimum: 0, maximum: 1000 } }
      : {}),
  };
  const number = kind === "integer" || kind === "boolean";
  return {
    ...rest,
    ...(kind === "library"
      ? { recordField: field.name }
      : recordField && recordField !== field.name
        ? { recordField }
        : {}),
    fields: inputs.fields.map((f) => (f.name === field.name ? next : f)),
    arguments: number
      ? inputs.arguments
      : inputs.arguments.filter((n) => n !== field.name),
  };
}
/** Renaming or removing a model keeps the contracts that name it consistent. */
export function followEntity(
  manifest: Manifest,
  from: string,
  to?: string,
): Manifest {
  const hooks = manifest.commerceHooks,
    c = manifest.configuration;
  const next: Manifest = {
    ...manifest,
    ...(hooks?.records?.some((r) => r.entity === from)
      ? {
          commerceHooks: {
            ...hooks,
            records: hooks.records.flatMap((r) =>
              r.entity !== from ? [r] : to ? [{ ...r, entity: to }] : [],
            ),
          },
        }
      : {}),
  };
  if (c?.entity !== from) return next;
  if (!to) return disableConfiguration(next);
  return {
    ...next,
    configuration: {
      ...c,
      entity: to,
      inputs: c.inputs && {
        ...c.inputs,
        fields: c.inputs.fields.map((f) =>
          f.references === from ? { ...f, references: to } : f,
        ),
      },
    },
  };
}
