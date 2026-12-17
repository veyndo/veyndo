/** Turn a private catalogue and a merchant limit into a reviewable mission, or inspect a supplied mission. */
import { useState } from "react";
import {
  Button,
  Field,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";
import BusinessTrials from "./BusinessTrials";

type Offer = {
  id: string;
  title: string;
  quantity: number;
  currency: string;
  scale: number;
  grossMinor: number;
};
type Props = {
  businessDraft?: string;
  parentRequest?: RequestFn;
  scope: string;
  request: RequestFn;
  offers?: Offer[];
  provider?: string;
  model?: string;
};

// Key order differs between the native JSON serializer and a browser.
function sameValue(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (
    !a ||
    !b ||
    typeof a !== "object" ||
    typeof b !== "object" ||
    Array.isArray(a) !== Array.isArray(b)
  )
    return false;
  const entries = Object.entries(a);
  return (
    entries.length === Object.keys(b).length &&
    entries.every(
      ([key, value]) =>
        Object.prototype.hasOwnProperty.call(b, key) &&
        sameValue(value, (b as Record<string, unknown>)[key]),
    )
  );
}

function amount(minor: number, scale: number) {
  const digits = String(minor).padStart(scale + 1, "0");
  return scale ? digits.slice(0, -scale) + "." + digits.slice(-scale) : digits;
}

export default function MissionBuilder({
  businessDraft,
  scope,
  parentRequest,
  request,
  offers = [],
  provider,
  model,
}: Props) {
  const t = useBuildingText();
  const [goal, setGoal] = useState("");
  const [limit, setLimit] = useState("");
  const [draft, setDraft] = useState("");
  const [submitted, setLocked] = useState(false);
  const [designing, setDesigning] = useState(false);
  const [failed, setFailed] = useState(false);
  const locked = submitted || designing;
  const [strict, setStrict] = useState(true);
  const [retry, setRetry] = useState(false);
  const [inference, setInference] = useState(false);
  const [selected, setSelected] = useState(() =>
    offers.slice(0, 8).map((o) => o.id),
  );
  const options = offers.filter((o) => selected.includes(o.id));
  const route =
    provider && ["openai", "anthropic", "ollama"].includes(provider) && model
      ? { provider, model }
      : undefined;
  const number = Number(limit);
  const valid =
    goal.trim() &&
    options.length > 0 &&
    options.length <= 8 &&
    options.every(
      (o) => o.currency === offers[0].currency && o.scale === offers[0].scale,
    ) &&
    /^\d+$/.test(limit) &&
    Number.isSafeInteger(number);
  async function compose(planTeam = false) {
    if (!valid || locked) return;
    const ai = inference && route && options.length > 1 ? route : undefined;
    const operations = ["cart.create", "cart.replace", "cart.quote"];
    const choices = options.map((offer, i) => ({
      id: "option_" + (i + 1),
      label:
        offer.title +
        " × " +
        offer.quantity +
        " · " +
        amount(offer.grossMinor, offer.scale) +
        " " +
        offer.currency,
      action: {
        kind: "basket",
        items: [{ id: offer.id, quantity: offer.quantity }],
        currency: offer.currency,
        scale: offer.scale,
        limitMinor: number,
      },
    }));
    const root = {
      id: "merchant",
      resources: options.map((o) => o.id),
      operations,
      maxCalls: 3 * options.length,
      maxDecisions: ai ? 1 : 0,
    };
    setFailed(false);
    if (planTeam && parentRequest && route) {
      setDesigning(true);
      setDraft("");
      const mandate = {
        tryRemaining: !!ai && retry,
        maxCalls: choices.length * 3,
        maxDecisions: ai ? 1 : 0,
        expiresAt: Math.floor(Date.now() / 1000) + 3600,
        options: choices,
        outcomes: [choices.map((o) => o.id)],
      };
      try {
        const result = await parentRequest("/api/developer/generate", {
          mode: "mission",
          environment: scope,
          prompt: goal,
          inference: route,
          mandate,
        });
        const proposal = result?.missionSource;
        if (
          !proposal ||
          result.queued !== false ||
          result.admissionChecked !== false ||
          !sameValue(result.planner, route) ||
          !Array.isArray(proposal.agents) ||
          proposal.agents.some(
            (a: { inference?: unknown }) =>
              a.inference != null && !sameValue(a.inference, route),
          ) ||
          result.environment !== scope ||
          proposal.scope !== scope ||
          proposal.objective !== goal ||
          proposal.format !== 5 ||
          proposal.expiresAt !== mandate.expiresAt ||
          proposal.agents?.[0]?.maxCalls !== mandate.maxCalls ||
          proposal.agents[0].maxDecisions !== mandate.maxDecisions
        )
          throw Error();
        // Studio offers one outcome. Every option must survive exactly once
        // and every task must remain part of that outcome.
        const remaining = new Map(choices.map((c) => [c.id, c]));
        const tasks = new Set<string>();
        if (!Array.isArray(proposal.tasks)) throw Error();
        for (const t of proposal.tasks) {
          if (
            !t.id ||
            tasks.has(t.id) ||
            !Array.isArray(t.options) ||
            !t.options.length
          )
            throw Error();
          const decides =
            t.options.length > 1 &&
            proposal.agents.some(
              (a: { id: string; inference?: unknown }) =>
                a.id === t.agent && a.inference != null,
            );
          if ((t.tryRemaining ?? false) !== (decides && mandate.tryRemaining))
            throw Error();
          tasks.add(t.id);
          for (const o of t.options) {
            if (!sameValue(remaining.get(o.id), o) || !remaining.delete(o.id))
              throw Error();
          }
        }
        if (
          remaining.size ||
          !Array.isArray(proposal.success) ||
          proposal.success.length !== 1 ||
          !Array.isArray(proposal.success[0]) ||
          !proposal.success[0].every((id: string) => tasks.delete(id)) ||
          tasks.size
        )
          throw Error();
        setDraft(JSON.stringify(proposal, null, 2));
      } catch {
        setFailed(true);
      } finally {
        setDesigning(false);
      }
      return;
    }
    const fallback = ai ? [] : choices.slice(1);
    const primary = ai ? choices : choices.slice(0, 1);
    const agents = [
      root,
      {
        id: "buyer",
        parent: root.id,
        resources: primary.map((o) => o.action.items[0].id),
        operations,
        maxCalls: ai && retry ? primary.length * 3 : 3,
        maxDecisions: ai ? 1 : 0,
        inference: ai,
      },
    ];
    const tasks = [
      {
        id: "preferred",
        agent: "buyer",
        instruction: goal,
        tryRemaining: !!ai && retry,
        options: primary,
        when: {},
      },
    ];
    if (fallback.length) {
      agents.push({
        id: "alternative",
        parent: root.id,
        resources: fallback.map((o) => o.action.items[0].id),
        operations,
        maxCalls: fallback.length * 3,
        maxDecisions: 0,
      });
      tasks.push({
        id: "replacement",
        agent: "alternative",
        instruction: goal,
        options: fallback,
        tryRemaining: false,
        when: { preferred: false },
      });
    }
    const mission = {
      format: 5,
      scope,
      objective: goal,
      expiresAt: Math.floor(Date.now() / 1000) + 3600,
      agents,
      tasks,
      success: [tasks.map((task) => task.id)],
    };
    setDraft(JSON.stringify(mission, null, 2));
  }
  function change() {
    setFailed(false);
    setDraft("");
  }
  return (
    <details className="app-model-card">
      <summary>{t("missionTitle")}</summary>
      <p>
        {t("missionIntro")} <code>{scope}</code>
      </p>
      {!!offers.length && (
        <>
          <Field label={t("missionGoal")}>
            <TextArea
              disabled={locked}
              rows={2}
              maxLength={800}
              value={goal}
              onChange={(e) => {
                setGoal(e.target.value);
                change();
              }}
            />
          </Field>
          <Field label={t("missionLimit") + " · " + offers[0].currency}>
            <TextInput
              disabled={locked}
              inputMode="numeric"
              value={limit}
              onChange={(e) => {
                setLimit(e.target.value);
                change();
              }}
            />
          </Field>
          {valid && (
            <p>
              {amount(number, offers[0].scale)} {offers[0].currency}
            </p>
          )}
          <p>{t("missionOrder")}</p>
          {offers.map((offer) => (
            <label key={offer.id}>
              <input
                type="checkbox"
                checked={selected.includes(offer.id)}
                disabled={
                  locked ||
                  (!selected.includes(offer.id) && selected.length >= 8)
                }
                onChange={(e) => {
                  setSelected(
                    e.target.checked
                      ? [...selected, offer.id]
                      : selected.filter((id) => id !== offer.id),
                  );
                  change();
                }}
              />
              {offer.title} × {offer.quantity} ·{" "}
              {amount(offer.grossMinor, offer.scale)} {offer.currency}
            </label>
          ))}
          {route && options.length > 1 && (
            <label>
              <input
                type="checkbox"
                checked={inference}
                disabled={locked}
                onChange={(e) => {
                  setInference(e.target.checked);
                  change();
                }}
              />
              {t("missionChoose")} {route.provider} / {route.model}
            </label>
          )}
          {route && options.length > 1 && inference && (
            <label>
              <input
                type="checkbox"
                checked={retry}
                disabled={locked}
                onChange={(e) => {
                  setRetry(e.target.checked);
                  change();
                }}
              />
              {t("missionRetry")}
            </label>
          )}
          <Button
            type="button"
            disabled={!valid || locked}
            onClick={() => void compose()}
          >
            {t("missionCompose")}
          </Button>
          {parentRequest && route && (
            <>
              <p>
                {t("missionPlanningHelp")} {route.provider} / {route.model}
              </p>
              <Button
                type="button"
                disabled={!valid || locked}
                onClick={() => void compose(true)}
              >
                {t("missionPlanner")}
              </Button>
            </>
          )}
          {failed && <p role="alert">{t("missionPlanningFailed")}</p>}
        </>
      )}
      <Field label={t("missionSource")}>
        <TextArea
          value={draft}
          rows={draft ? 12 : 3}
          disabled={locked}
          onChange={(e) => setDraft(e.target.value)}
        />
      </Field>
      {draft.trim() && businessDraft && (
        <label>
          <input
            type="checkbox"
            checked={strict}
            disabled={locked}
            onChange={(e) => setStrict(e.target.checked)}
          />
          {t("missionStrict")}
        </label>
      )}
      {draft.trim() && (
        <BusinessTrials
          key={JSON.stringify([draft, strict, businessDraft])}
          businessDraft={strict ? businessDraft : undefined}
          draft={draft}
          request={request}
          scope={scope}
          mission
          onStarted={setLocked}
        />
      )}
    </details>
  );
}
