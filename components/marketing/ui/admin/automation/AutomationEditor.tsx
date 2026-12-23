/** AutomationEditor: focused form view with explicit typed inputs and callbacks. */
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import {
  Button,
  Field,
  Select,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useAutomationText } from "../../../../../frontend/src/shared/i18n/automation-i18n";
import { channelUrl } from "../channels/channel-model";
import PromotionSchedule from "./PromotionSchedule";
import { shopScope } from "../../../../../frontend/src/shared/api/shop-scope";
import { useConnectedText } from "../../../../../frontend/src/shared/i18n/connected-i18n";
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import { type Config, type Kind } from "./automation-types";

import { useState } from "react";
import { useContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import ContentLanguagePicker from "../../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import FlowBuilder from "./FlowBuilder";
import RuleBuilder from "./RuleBuilder";
import RuleHistory from "./RuleHistory";
export type AutomationEditorProps = {
  run: (fn: () => Promise<void>, reload?: boolean) => Promise<void>;
  request: import("../../../../../frontend/src/admin/shell/studio-types").RequestFn;
  kind: Kind;
  id: string;
  advanced: string;
  data: Record<string, any>;
  setRevision: React.Dispatch<React.SetStateAction<number>>;
  /** Takes over the saved definition: the server names the shop-specific values in it. */
  setData: (data: Record<string, any>) => void;
  w: ReturnType<typeof useWorkbenchText>["w"];
  setId: React.Dispatch<React.SetStateAction<string>>;
  revision: number;
  update: (key: string, value: unknown) => void;
  x: ReturnType<typeof useConnectedText>["x"];
  imported: string;
  setImported: React.Dispatch<React.SetStateAction<string>>;
  busy: boolean;
  manage: boolean;
  canCompare?: boolean;
  catalog: import("./RuleBuilder").AutomationCatalog;
  rows: Record<Kind, Config[]>;
  locale: ReturnType<typeof useWorkbenchText>["locale"];
  setAdvanced: React.Dispatch<React.SetStateAction<string>>;
};
export default function AutomationEditor({
  run,
  request,
  kind,
  id,
  advanced,
  data,
  setRevision,
  setData,
  w,
  setId,
  revision,
  update,
  x,
  imported,
  setImported,
  busy,
  manage,
  canCompare = false,
  catalog,
  rows,
  locale,
  setAdvanced,
}: AutomationEditorProps) {
  const { mainLocale } = useContentLanguage();
  const { a } = useAutomationText();
  const [checked, setChecked] = useState<string>();
  const draft = advanced.trim() || JSON.stringify(data);
  const draftKey = JSON.stringify([id, revision, draft]);
  const categories: any[] =
    useRead(request, "/api/merchant/categories", {
      enabled: kind === "channels",
    }).data?.elements ?? [];
  return (
    <form
      className="automation-form"
      onSubmit={(e) => {
        e.preventDefault();
        void run(async () => {
          const result = await request(
            `/api/automation/${kind}/${id}`,
            {
              revision,
              data: JSON.parse(draft),
            },
            "PUT",
          );
          setRevision(result.revision);
          if (result.data) {
            setData(result.data);
            setAdvanced("");
          }
        });
      }}
    >
      <Field label={w("identifier")}>
        <TextInput
          value={id}
          onChange={(e) => setId(e.target.value)}
          required
          pattern="[a-z][a-z0-9_]{0,31}"
          disabled={revision > 0}
        />
      </Field>
      <ContentLanguagePicker />
      <LocalizedField
        label={w("title")}
        value={data.name ?? {}}
        required
        maxLength={100}
        onChange={(name) => update("name", name)}
      />
      <label className="checkbox-label">
        <input
          type="checkbox"
          checked={data.active}
          onChange={(e) => update("active", e.target.checked)}
        />
        {w("enabled")}
      </label>
      {kind === "rules" && (
        <details>
          <summary>{x("import")}</summary>
          <textarea
            aria-label={x("import")}
            value={imported}
            onChange={(e) => setImported(e.target.value)}
          />
          <Button
            type="button"
            disabled={busy || !manage || !imported.trim()}
            onClick={() =>
              void run(async () => {
                const v = await request(
                  "/api/automation/import-condition",
                  JSON.parse(imported),
                );
                update("condition", v.condition);
              })
            }
          >
            {x("import")}
          </Button>
        </details>
      )}
      {kind === "rules" && (
        <RuleBuilder
          value={data.condition}
          onChange={(r) => update("condition", r)}
          catalog={catalog}
        />
      )}
      {kind === "rules" && canCompare && (
        <RuleHistory
          request={request}
          id={id}
          revision={revision}
          condition={data.condition}
          flows={rows.flows}
          advanced={!!advanced.trim()}
        />
      )}
      {kind === "promotions" && (
        <>
          <Field label={w("coupon")}>
            <TextInput
              value={data.code ?? ""}
              placeholder={w("automatic")}
              onChange={(e) => update("code", e.target.value || null)}
            />
          </Field>
          <Field label={w("discountType")}>
            <Select
              value={data.kind}
              onChange={(e) => update("kind", e.target.value)}
            >
              <option value="percentage">{w("percentage")}</option>
              <option value="absolute">{w("absolute")}</option>
              <option value="free_shipping">{w("shippingFree")}</option>
            </Select>
          </Field>
          <Field label={w("amount")}>
            <TextInput
              type="number"
              min={0}
              step=".01"
              value={data.amount}
              onChange={(e) => update("amount", Number(e.target.value))}
            />
          </Field>
          <Field label={w("maxUses")}>
            <TextInput
              type="number"
              min={1}
              value={data.maxUses ?? ""}
              onChange={(e) =>
                update(
                  "maxUses",
                  e.target.value ? Number(e.target.value) : null,
                )
              }
            />
          </Field>
        </>
      )}
      {kind === "promotions" && (
        <label>
          {w("condition")}
          <select
            value={data.rule?.type === "ruleReference" ? data.rule.ruleId : ""}
            onChange={(e) =>
              update(
                "rule",
                e.target.value
                  ? { type: "ruleReference", ruleId: e.target.value }
                  : { type: "alwaysValid" },
              )
            }
          >
            <option value="">{w("chooseRule")}</option>
            {rows.rules.map((r) => (
              <option value={r.id} key={r.id}>
                {contentText(r.data.name ?? {}, locale, mainLocale) || r.id}
              </option>
            ))}
          </select>
          <RuleBuilder
            value={data.rule}
            onChange={(r) => update("rule", r)}
            catalog={catalog}
          />
        </label>
      )}
      {kind === "promotions" && (
        <PromotionSchedule data={data} update={update} />
      )}
      {kind === "flows" && (
        <>
          <FlowBuilder
            request={request}
            data={data}
            update={update}
            catalog={catalog}
          />
          {data.action !== "pipeline" && (
            <LocalizedField
              label={w("instruction")}
              value={data.instruction ?? {}}
              multiline
              required
              maxLength={3200}
              onChange={(instruction) => update("instruction", instruction)}
            />
          )}
          {(data.action === "ai_proposal" ||
            data.pipeline?.nodes?.some(
              (n: any) => n.action === "ai_proposal",
            )) && (
            <Field label={w("provider")}>
              <Select
                value={data.inference?.provider ?? "ollama"}
                onChange={(e) =>
                  update("inference", { provider: e.target.value })
                }
              >
                <option value="ollama">{w("localModel")}</option>
                <option value="openai">OpenAI</option>
                <option value="anthropic">Claude</option>
              </Select>
            </Field>
          )}
        </>
      )}
      {kind === "channels" && (
        <>
          <Field label={w("channelType")}>
            <Select
              value={data.kind}
              onChange={(e) => update("kind", e.target.value)}
            >
              <option value="storefront">{w("storefrontType")}</option>
              <option value="headless">{a("headless")}</option>
            </Select>
          </Field>
          <Field label={w("product")}>
            <TextInput
              value={data.productIds.join(", ")}
              onChange={(e) =>
                update(
                  "productIds",
                  e.target.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean),
                )
              }
            />
          </Field>
          <Field label={w("categoryNavigation")}>
            <Select
              value={data.navigationCategoryId ?? "catalog-root"}
              onChange={(e) => update("navigationCategoryId", e.target.value)}
            >
              {categories.map((cat) => (
                <option key={cat.id} value={cat.id}>
                  {cat.data.translations[locale.slice(0, 2)]?.name ??
                    cat.data.translations.en.name}
                </option>
              ))}
            </Select>
          </Field>
          <a
            href={channelUrl(shopScope(), id)}
            target="_blank"
            rel="noreferrer"
          >
            {w("preview")} ↗
          </a>
        </>
      )}
      <details>
        <summary>{w("details")}</summary>
        <textarea
          rows={12}
          value={advanced || JSON.stringify(data, null, 2)}
          onChange={(e) => setAdvanced(e.target.value)}
        />
      </details>
      <div className="studio-actions">
        {kind === "flows" && (
          <Button
            type="button"
            disabled={busy || !manage || !id}
            onClick={() => {
              setChecked(undefined);
              void run(async () => {
                await request(
                  `/api/automation/flows/${id}/validate`,
                  { revision, data: JSON.parse(draft) },
                  "POST",
                );
                setChecked(draftKey);
              }, false);
            }}
          >
            {a("checkFlowDraft")}
          </Button>
        )}
        <Button tone="primary" type="submit" disabled={busy || !manage}>
          {w("save")}
        </Button>
      </div>
      {kind === "flows" && (
        <div role="status">
          {checked === draftKey ? a("flowDraftChecked") : null}
        </div>
      )}
    </form>
  );
}
