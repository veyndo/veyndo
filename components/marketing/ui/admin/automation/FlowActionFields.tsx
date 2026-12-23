/** Focused source action forms expose only supported native parameters; app service dispatch stays in the app gateway. */
import { Field, Select } from "../../../../../frontend/src/kit/ui";
import JsonField from "./JsonField";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import FlowInputs from "./FlowInputs";
import ShopValue, { ValueCaption } from "./ShopValue";
import { useAgreementText } from "./agreement-i18n";
import type { AutomationCatalog } from "./RuleBuilder";
import { useAutomationText } from "../../../../../frontend/src/shared/i18n/automation-i18n";
export default function FlowActionFields({
  action,
  catalog,
  config,
  onChange,
}: {
  action: string;
  catalog?: AutomationCatalog;
  config: Record<string, any>;
  onChange: (c: Record<string, any>) => void;
}) {
  const { a } = useAutomationText();
  const agreement = useAgreementText();
  const field = (key: string, type = "text") => (
    <ValueCaption key={key} value={config[key]}>
      {a(key)}
      <ShopValue
        value={config[key]}
        onReplace={() => onChange({ ...config, [key]: "" })}
      >
        <input
          type={type}
          value={config[key] ?? ""}
          onChange={(e) => onChange({ ...config, [key]: e.target.value })}
        />
      </ShopValue>
    </ValueCaption>
  );
  const fields =
    action === "knowledge.extract"
      ? ["sourceId", "productId"]
      : action.endsWith(".tag")
        ? ["tags"]
        : action.includes("custom.field")
          ? ["field"]
          : action.endsWith("affiliate.and.campaign.code")
            ? ["affiliateCode", "campaignCode"]
            : action === "action.change.customer.group"
              ? ["groupId"]
              : action === "action.set.order.state"
                ? ["kind", "state"]
                : action === "action.generate.document"
                  ? ["kind"]
                  : action === "action.mail.send"
                    ? ["templateId"]
                    : action === "app_action"
                      ? []
                      : [];
  return (
    <div className="flow-action-fields">
      {action === "knowledge.extract" && (
        <p className="muted">{a("extractionFromEventHint")}</p>
      )}
      {fields.map((k) =>
        k === "tags" ? (
          <label key={k}>
            {a("tags")}
            <input
              value={(config.tags ?? []).join(", ")}
              onChange={(e) =>
                onChange({
                  ...config,
                  tags: e.target.value
                    .split(",")
                    .map((v) => v.trim())
                    .filter(Boolean),
                })
              }
            />
          </label>
        ) : (
          field(k)
        ),
      )}
      {action === "action.set.order.state" && (
        <p className="muted">{agreement("completeOnlyWhenDone")}</p>
      )}
      {["note", "ai_proposal"].includes(action) && (
        <LocalizedField
          label={a("instruction")}
          value={config.instruction ?? {}}
          multiline
          required
          maxLength={3200}
          onChange={(instruction) => onChange({ ...config, instruction })}
        />
      )}
      {action.includes("custom.field") && (
        <JsonField
          label={a("value")}
          value={config.value}
          onChange={(value) => onChange({ ...config, value })}
        />
      )}
      {action === "app_action" && (
        <div>
          <Field label={a("app")}>
            <Select
              value={config.app ?? ""}
              onChange={(e) => {
                const app = catalog?.apps.find((a) => a.id === e.target.value);
                onChange({
                  app: e.target.value,
                  action:
                    app?.manifest.actions.find((a: any) => a.flowAllowed)
                      ?.name ?? "",
                  arguments: {},
                });
              }}
            >
              <option value="">—</option>
              {catalog?.apps
                .filter((a) =>
                  a.manifest.actions.some((x: any) => x.flowAllowed),
                )
                .map((app) => (
                  <option key={app.id} value={app.id}>
                    {app.manifest.name.en ?? app.id}
                  </option>
                ))}
            </Select>
          </Field>
          <Field label={a("action")}>
            <Select
              value={config.action ?? ""}
              onChange={(e) =>
                onChange({ ...config, action: e.target.value, arguments: {} })
              }
            >
              <option value="">—</option>
              {catalog?.apps
                .find((a) => a.id === config.app)
                ?.manifest.actions.filter((a: any) => a.flowAllowed)
                .map((item: any) => (
                  <option key={item.name} value={item.name}>
                    {item.name}
                  </option>
                ))}
            </Select>
          </Field>
          <FlowInputs
            key={`${config.app}:${config.action}`}
            action={catalog?.apps
              .find((a) => a.id === config.app)
              ?.manifest.actions.find((a: any) => a.name === config.action)}
            value={config.arguments ?? {}}
            onChange={(arguments_) =>
              onChange({ ...config, arguments: arguments_ })
            }
          />
        </div>
      )}
      {action === "action.grant.download.access" && (
        <label>
          <input
            type="checkbox"
            checked={config.value ?? true}
            onChange={(e) => onChange({ ...config, value: e.target.checked })}
          />
          {a("value")}
        </label>
      )}
      {action === "action.change.customer.status" && (
        <label>
          <input
            type="checkbox"
            checked={config.active ?? true}
            onChange={(e) => onChange({ ...config, active: e.target.checked })}
          />
          {a("customer")}
        </label>
      )}
    </div>
  );
}
