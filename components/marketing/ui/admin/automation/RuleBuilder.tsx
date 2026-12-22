/** Visual recursive rule tree: AND/OR/NOT groups, typed facts and editable leaf conditions. */
import { Button, Field, Select } from "../../../../../frontend/src/kit/ui";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import AgreementField, {
  firstQuestion,
  type FieldKind,
} from "./AgreementField";
import { useAgreementText } from "./agreement-i18n";
import ShopValue, { shownValue } from "./ShopValue";
import SourceRuleFields from "./SourceRuleFields";
import {
  fromSource,
  toSource,
  sourceRule,
  type SourceDefinition,
} from "./source-rules";
import { useAutomationText } from "../../../../../frontend/src/shared/i18n/automation-i18n";
import { useState } from "react";
import { useConnectedText } from "../../../../../frontend/src/shared/i18n/connected-i18n";
export type Rule = Record<string, any>;
export type AutomationCatalog = {
  rules?: { id: string; name: Record<string, string>; revision: number }[];
  sourceConditions?: SourceDefinition[];
  actions?: string[];
  conditions: string[];
  fields: string[];
  events: string[];
  apps: { id: string; manifest: any }[];
  /** The fields about an agreement with their kind and operators. */
  fieldKinds?: Record<string, FieldKind>;
};
export const newRule = (type: string): Rule =>
  type === "ruleReference"
    ? { type, ruleId: "" }
    : type === "andContainer" || type === "orContainer"
      ? { type, children: [{ type: "alwaysValid" }] }
      : type === "notContainer"
        ? { type, child: { type: "alwaysValid" } }
        : type === "cartCartAmount"
          ? { type, operator: ">=", amount: 100 }
          : type === "cartLineItemCount"
            ? { type, operator: ">=", count: 1 }
            : type === "customerLoggedIn"
              ? { type, isLoggedIn: true }
              : type === "contextField"
                ? { type, field: "customer.email", operator: "=", value: "" }
                : type === "eventField"
                  ? {
                      type,
                      path: "sourceKind",
                      operator: "=",
                      value: "support_email",
                    }
                  : ["alwaysValid"].includes(type)
                    ? { type }
                    : { type, values: [], operator: "=" };
export default function RuleBuilder({
  value,
  onChange,
  catalog,
  depth = 0,
}: {
  value: Rule;
  onChange: (r: Rule) => void;
  catalog: AutomationCatalog;
  depth?: number;
}) {
  const { x } = useConnectedText();
  const agreement = useAgreementText();
  const { mainLocale } = useContentLanguage();
  const { a, locale } = useAutomationText();
  const source = catalog.sourceConditions?.find((d) => d.type === value.name);
  const [input, setInput] = useState("");
  const group = ["andContainer", "orContainer"].includes(value.type);
  const not = value.type === "notContainer";
  const asked =
    value.type === "contextField"
      ? catalog.fieldKinds?.[value.field]
      : undefined;
  const numeric = ["cartCartAmount", "cartLineItemCount"].includes(value.type);
  const set = (key: string, v: unknown) => onChange({ ...value, [key]: v });
  return (
    <div className={`rule-node ${group || not ? "rule-group" : "rule-leaf"}`}>
      <div className="rule-node-head">
        <span className="rule-node-dot" />
        <select
          aria-label={x("field")}
          value={source ? `source:${source.type}` : value.type}
          onChange={(e) => {
            const def = catalog.sourceConditions?.find(
              (d) => `source:${d.type}` === e.target.value,
            );
            onChange(def ? sourceRule(def) : newRule(e.target.value));
          }}
        >
          {catalog.conditions.map((type) => (
            <option value={type} key={type}>
              {type === "ruleReference" ? a(type) : x(type)}
            </option>
          ))}
          <optgroup label={a("original")}>
            {catalog.sourceConditions?.map((d) => (
              <option
                key={d.type}
                value={`source:${d.type}`}
                disabled={!d.supported}
              >
                {a(d.type)}
                {!d.supported ? ` · ${a("missing")}` : ""}
              </option>
            ))}
          </optgroup>
        </select>
        <span className="rule-depth">{depth + 1}</span>
      </div>
      {value.type === "ruleReference" && (
        <Field label={a("ruleReference")}>
          <Select
            value={value.ruleId ?? ""}
            onChange={(e) => set("ruleId", e.target.value)}
          >
            <option value="">—</option>
            {catalog.rules?.map((r) => (
              <option key={r.id} value={r.id}>
                {contentText(r.name, locale, mainLocale) || r.id}
              </option>
            ))}
          </Select>
        </Field>
      )}
      {source ? (
        <SourceRuleFields
          definition={source}
          config={value.config}
          onChange={(config) => set("config", config)}
          renderChild={(node, update) => (
            <RuleBuilder
              value={fromSource(node)}
              onChange={(next) => update(toSource(next))}
              catalog={catalog}
              depth={depth + 1}
            />
          )}
        />
      ) : group ? (
        <>
          <div className="rule-children">
            {value.children.map((r: Rule, i: number) => (
              <div className="rule-branch" key={i}>
                <RuleBuilder
                  value={r}
                  catalog={catalog}
                  depth={depth + 1}
                  onChange={(next) =>
                    set(
                      "children",
                      value.children.map((v: Rule, j: number) =>
                        j === i ? next : v,
                      ),
                    )
                  }
                />
                <button
                  type="button"
                  className="rule-remove"
                  aria-label={x("remove")}
                  onClick={() =>
                    set(
                      "children",
                      value.children.filter((_: Rule, j: number) => j !== i),
                    )
                  }
                >
                  ×
                </button>
              </div>
            ))}
          </div>
          <Button
            type="button"
            disabled={depth >= 8 || value.children.length >= 20}
            onClick={() =>
              set("children", [...value.children, { type: "alwaysValid" }])
            }
          >
            + {x("add")}
          </Button>
        </>
      ) : not ? (
        <div className="rule-children">
          <RuleBuilder
            value={value.child}
            onChange={(r) => set("child", r)}
            catalog={catalog}
            depth={depth + 1}
          />
        </div>
      ) : (
        <div className="rule-values">
          {value.type === "customerEmail" ? (
            <>
              <select
                aria-label={x("operator")}
                value={value.operator}
                onChange={(e) => set("operator", e.target.value)}
              >
                <option>=</option>
                <option>!=</option>
              </select>
              <ShopValue value={value.email} onReplace={() => set("email", "")}>
                <input
                  aria-label={x("value")}
                  value={value.email}
                  onChange={(e) => set("email", e.target.value)}
                />
              </ShopValue>
            </>
          ) : numeric ? (
            <>
              <select
                aria-label={x("operator")}
                value={value.operator}
                onChange={(e) => set("operator", e.target.value)}
              >
                {["=", "!=", ">", ">=", "<", "<="].map((op) => (
                  <option key={op}>{op}</option>
                ))}
              </select>
              <input
                aria-label={x("value")}
                type="number"
                min={0}
                step=".01"
                value={value.amount ?? value.count}
                onChange={(e) =>
                  set(
                    value.type === "cartCartAmount" ? "amount" : "count",
                    Number(e.target.value),
                  )
                }
              />
            </>
          ) : value.type === "customerLoggedIn" ? (
            <label className="checkbox-label">
              <input
                type="checkbox"
                checked={value.isLoggedIn ?? true}
                onChange={(e) => set("isLoggedIn", e.target.checked)}
              />
              {x("customerLoggedIn")}
            </label>
          ) : ["contextField", "eventField"].includes(value.type) ? (
            <>
              {value.type === "contextField" ? (
                <select
                  aria-label={x("field")}
                  value={value.field}
                  onChange={(e) => {
                    const kind = catalog.fieldKinds?.[e.target.value];
                    onChange({
                      ...value,
                      field: e.target.value,
                      ...(kind
                        ? firstQuestion(kind)
                        : asked && { operator: "=", value: "" }),
                    });
                  }}
                >
                  {catalog.fields.map((f) => (
                    <option key={f} value={f}>
                      {(catalog.fieldKinds?.[f] && agreement(f)) ?? f}
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  aria-label={x("field")}
                  value={value.path}
                  onChange={(e) => set("path", e.target.value)}
                />
              )}
              {asked ? (
                <AgreementField
                  field={asked}
                  operator={value.operator}
                  value={value.value}
                  onChange={(next) => onChange({ ...value, ...next })}
                />
              ) : (
                <>
                  <select
                    aria-label={x("operator")}
                    value={value.operator}
                    onChange={(e) => set("operator", e.target.value)}
                  >
                    {["=", "!=", "empty", "contains", ">", ">=", "<", "<="].map(
                      (op) => (
                        <option key={op}>{op}</option>
                      ),
                    )}
                  </select>
                  <ShopValue
                    value={value.value}
                    onReplace={() => set("value", "")}
                  >
                    <input
                      aria-label={x("value")}
                      value={String(value.value ?? "")}
                      onChange={(e) => {
                        const v = e.target.value;
                        set(
                          "value",
                          v === "true"
                            ? true
                            : v === "false"
                              ? false
                              : value.field === "cart.quantity"
                                ? Number(v)
                                : v,
                        );
                      }}
                    />
                  </ShopValue>
                </>
              )}
            </>
          ) : value.values ? (
            <>
              <select
                aria-label={x("operator")}
                value={value.operator ?? "="}
                onChange={(e) => set("operator", e.target.value)}
              >
                {["=", "!=", "empty"].map((op) => (
                  <option key={op}>{op}</option>
                ))}
              </select>
              <div className="rule-tokens">
                {value.values.map((v: string) => (
                  <button
                    type="button"
                    key={v}
                    title={x("remove")}
                    onClick={() =>
                      set(
                        "values",
                        value.values.filter((s: string) => s !== v),
                      )
                    }
                  >
                    {shownValue(v)} ×
                  </button>
                ))}
              </div>
              <input
                aria-label={x("value")}
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    if (input.trim() && !value.values.includes(input.trim()))
                      set("values", [...value.values, input.trim()]);
                    setInput("");
                  }
                }}
              />
              <Button
                type="button"
                disabled={!input.trim()}
                onClick={() => {
                  set("values", [...value.values, input.trim()]);
                  setInput("");
                }}
              >
                +
              </Button>
            </>
          ) : null}
        </div>
      )}
    </div>
  );
}
