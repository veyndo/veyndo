/** Edits one cinematic element from its JSON Schema: text in the editor's single content language, real products and owned media pickers, lists with add/remove/move, and button targets; every change becomes one `setPart` command through the inspector. */
import { z } from "zod";
import LocalizedField from "../../../../frontend/src/shared/i18n/LocalizedField";
import { mediaImage } from "../../../../frontend/src/shared/media/product-media";
import type { SiteProduct } from "../Renderer";
import type { Page } from "../model";
import { cinematicElement, parseCinematic } from "./elements";
import {
  hasCinematicWord,
  useCinematicText,
  type CinematicWord,
} from "./cinematic-i18n";

type Schema = {
  type?: string;
  enum?: string[];
  format?: string;
  properties?: Record<string, Schema>;
  required?: string[];
  items?: Schema;
  additionalProperties?: Schema;
  minimum?: number;
  maxLength?: number;
  maximum?: number;
  minItems?: number;
  maxItems?: number;
  default?: unknown;
};
type Value = any;

/** A minimal valid value for a schema node (new list entries, newly enabled options). */
export function blank(schema: Schema, image: string): Value {
  if (schema.default !== undefined) return structuredClone(schema.default);
  if (schema.additionalProperties) return {};
  if (schema.enum) return schema.enum[0];
  switch (schema.type) {
    case "object":
      return Object.fromEntries(
        (schema.required ?? []).map((k) => [
          k,
          blank(schema.properties![k], image),
        ]),
      );
    case "array":
      return Array.from({ length: schema.minItems ?? 0 }, () =>
        blank(schema.items!, image),
      );
    case "integer":
    case "number":
      return Math.max(0, schema.minimum ?? 0);
    case "boolean":
      return false;
    case "string":
      return schema.format === "site-image" ? image : "";
  }
  return null;
}

export default function CinematicForm({
  id,
  config,
  products,
  pages,
  disabled,
  onChange,
}: {
  id: string;
  config: Record<string, unknown>;
  products: SiteProduct[];
  pages: Page[];
  disabled: boolean;
  onChange: (config: Record<string, unknown>) => void;
}) {
  const c = useCinematicText();
  const element = cinematicElement(id);
  if (!element) return null;
  const schema = z.toJSONSchema(element.config, {
    target: "draft-2020-12",
    io: "input",
  }) as Schema;
  const images = products
    .map((p) => ({ name: p.name, url: mediaImage(p.media) }))
    .filter((x) => x.url);
  const firstImage = images[0]?.url ?? "";
  const label = (name: string) => {
    const key = `f.${name}`;
    return name && hasCinematicWord(key) ? c(key) : "";
  };
  const choice = (value: string) => {
    const key = `v.${value}`;
    return hasCinematicWord(key) ? c(key) : value;
  };

  const field = (
    name: string,
    spec: Schema,
    value: Value,
    set: (v: Value) => void,
    required: boolean,
  ): React.ReactNode => {
    const key = name;
    // Optional settings can be removed again; an empty optional text simply disappears.
    const clear = required ? undefined : () => set(undefined);
    if (spec.additionalProperties)
      return (
        <LocalizedField
          key={key}
          label={label(name)}
          value={(value ?? {}) as Record<string, string>}
          multiline={(spec.additionalProperties.maxLength ?? 0) > 200}
          maxLength={spec.additionalProperties.maxLength}
          disabled={disabled}
          onChange={(map) =>
            set(Object.values(map).some((v) => v) || required ? map : undefined)
          }
        />
      );
    if (spec.format === "site-link")
      return (
        <fieldset key={key} className="cine-form-group">
          <legend>{label(name)}</legend>
          <label>
            {label("target")}
            <select
              value={value?.kind ?? ""}
              disabled={disabled}
              onChange={(e) =>
                set(
                  e.target.value
                    ? {
                        kind: e.target.value,
                        target:
                          e.target.value === "product"
                            ? (products[0]?.id ?? "")
                            : "",
                      }
                    : undefined,
                )
              }
            >
              {!required && <option value="">{choice("none")}</option>}
              {["product", "page", "category", "url"].map((k) => (
                <option key={k} value={k}>
                  {choice(k)}
                </option>
              ))}
            </select>
          </label>
          {value?.kind === "product" && (
            <select
              value={value.target}
              disabled={disabled}
              aria-label={label("productId")}
              onChange={(e) => set({ ...value, target: e.target.value })}
            >
              {products.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          )}
          {value?.kind === "page" && (
            <select
              value={value.target}
              disabled={disabled}
              aria-label={choice("page")}
              onChange={(e) => set({ ...value, target: e.target.value })}
            >
              <option value="">{c("choose")}</option>
              {pages.map((p) => (
                <option key={p.id} value={p.slug}>
                  {p.slug}
                </option>
              ))}
            </select>
          )}
          {(value?.kind === "url" || value?.kind === "category") && (
            <input
              value={value.target}
              disabled={disabled}
              aria-label={choice(value.kind)}
              maxLength={2000}
              onChange={(e) => set({ ...value, target: e.target.value })}
            />
          )}
          {value && (
            <LocalizedField
              label={label("label")}
              value={value.label ?? {}}
              maxLength={80}
              disabled={disabled}
              onChange={(map) => set({ ...value, label: map })}
            />
          )}
        </fieldset>
      );
    if (spec.type === "array")
      return (
        <fieldset key={key} className="cine-form-group">
          <legend>{label(name)}</legend>
          <ol className="cine-form-list">
            {((value ?? []) as Value[]).map((item, i, all) => (
              <li key={i}>
                {field(
                  name === "frames"
                    ? "image"
                    : name === "items" && spec.items?.additionalProperties
                      ? "text"
                      : "",
                  spec.items!,
                  item,
                  (v) => {
                    const next = [...all];
                    next[i] = v;
                    set(next);
                  },
                  true,
                )}
                <span className="designer-toolbar-actions">
                  <button
                    type="button"
                    disabled={disabled || i === 0}
                    onClick={() => {
                      const next = [...all];
                      [next[i - 1], next[i]] = [next[i], next[i - 1]];
                      set(next);
                    }}
                  >
                    {c("moveUp")}
                  </button>
                  <button
                    type="button"
                    disabled={disabled || all.length <= (spec.minItems ?? 0)}
                    onClick={() => set(all.filter((_, j) => j !== i))}
                  >
                    {c("remove")}
                  </button>
                </span>
              </li>
            ))}
          </ol>
          <button
            type="button"
            disabled={disabled || (value ?? []).length >= (spec.maxItems ?? 16)}
            onClick={() =>
              set([...(value ?? []), blank(spec.items!, firstImage)])
            }
          >
            {c("add")}
          </button>
        </fieldset>
      );
    if (spec.type === "object")
      return (
        <fieldset key={key} className="cine-form-group">
          {name && <legend>{label(name)}</legend>}
          {Object.entries(spec.properties ?? {}).map(([k, s]) =>
            field(
              k,
              s,
              value?.[k],
              (v) => {
                const next = { ...(value ?? {}) };
                if (v === undefined) delete next[k];
                else next[k] = v;
                set(next);
              },
              (spec.required ?? []).includes(k),
            ),
          )}
        </fieldset>
      );
    if (spec.enum)
      return (
        <label key={key}>
          {label(name)}
          <select
            value={value ?? spec.default ?? ""}
            disabled={disabled}
            onChange={(e) => set(e.target.value)}
          >
            {spec.enum.map((v) => (
              <option key={v} value={v}>
                {choice(v)}
              </option>
            ))}
          </select>
        </label>
      );
    if (spec.format === "product-id")
      return (
        <label key={key}>
          {label("productId")}
          <select
            value={value ?? ""}
            disabled={disabled}
            onChange={(e) => set(e.target.value || clear?.())}
          >
            {!required && <option value="">{choice("none")}</option>}
            {products.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
      );
    if (spec.format === "site-image")
      return (
        <div key={key} className="cine-form-media">
          <label>
            {label(name || "image")}
            <input
              value={value ?? ""}
              disabled={disabled}
              maxLength={2000}
              onChange={(e) => set(e.target.value || clear?.())}
            />
          </label>
          <select
            value=""
            disabled={disabled}
            aria-label={c("fromProducts")}
            onChange={(e) => e.target.value && set(e.target.value)}
          >
            <option value="">{c("fromProducts")}</option>
            {images.map((m) => (
              <option key={m.url} value={m.url}>
                {m.name}
              </option>
            ))}
          </select>
        </div>
      );
    if (spec.format === "date-time")
      return (
        <label key={key}>
          {label(name)}
          <input
            type="datetime-local"
            disabled={disabled}
            value={typeof value === "string" ? value.slice(0, 16) : ""}
            onChange={(e) =>
              e.target.value &&
              set(
                new Date(e.target.value).toISOString().replace(/\.\d+Z$/, "Z"),
              )
            }
          />
        </label>
      );
    if (spec.type === "integer" || spec.type === "number")
      return (
        <label key={key}>
          {label(name)} <output>{value ?? spec.default}</output>
          <input
            type="range"
            min={spec.minimum}
            max={spec.maximum}
            disabled={disabled}
            value={value ?? spec.default ?? spec.minimum ?? 0}
            onChange={(e) => set(Number(e.target.value))}
          />
        </label>
      );
    if (spec.type === "boolean")
      return (
        <label key={key} className="cine-form-check">
          <input
            type="checkbox"
            checked={!!value}
            disabled={disabled}
            onChange={(e) => set(e.target.checked)}
          />
          {label(name)}
        </label>
      );
    return (
      <label key={key}>
        {label(name)}
        <input
          value={value ?? ""}
          disabled={disabled}
          maxLength={2000}
          onChange={(e) => set(e.target.value || clear?.())}
        />
      </label>
    );
  };
  const valid = parseCinematic(id, config).ok;
  return (
    <section className="cine-form" aria-label={c("element")}>
      <h3>{c(id as CinematicWord)}</h3>
      {!valid && <p className="designer-shoppers-error">{c("invalid")}</p>}
      {field("", schema, config, (v) => onChange(v ?? {}), true)}
    </section>
  );
}
