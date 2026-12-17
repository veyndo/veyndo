/** Shows the typed facts of a proposed operation from the operations graph; presentation only, admission stays on the server. */
import { useEffect, useState } from "react";
import { Badge, Button, type Tone } from "../../kit/ui";
import { createApiClient } from "../../kit/api";
import { forApps, type ApiRequestFn } from "../api/types";
import "./operation-facts.css";
import {
  useOperationFactsText,
  type OperationFactsWord,
} from "./operation-facts-i18n";

/** The planner view of one operation, as `merchant.operations.list` returns it. */
export type PlannedOperation = {
  scope?: string;
  name: string;
  readOnly: boolean;
  cost: string;
  requiresApproval: boolean;
  facts: {
    permissions: string[];
    writes: boolean;
    reversibility: { kind: string; by?: string };
    risk: "low" | "medium" | "high";
    data: { entities: string[]; pii: boolean; money: boolean; stock: boolean };
    effects: string[];
    conditions: string[];
  };
};
export type OperationFactsIndex = Record<string, PlannedOperation>;

const loaded = new WeakMap<object, Promise<OperationFactsIndex>>();
/** Loads the operations graph once per Studio request function; a failed read shows no facts rather than guessing. */
export function useOperationFacts(request?: ApiRequestFn) {
  const [index, setIndex] = useState<OperationFactsIndex>({});
  useEffect(() => {
    if (!request) return;
    let current = true;
    let pending = loaded.get(request);
    if (!pending) {
      pending = createApiClient(forApps(request))
        .call("merchant.operations.list", { includeUnavailable: true })
        .then((result) => {
          const graph = result as {
            scope?: string;
            operations?: PlannedOperation[];
          };
          return Object.fromEntries(
            (graph?.operations ?? []).map((operation) => [
              operation.name,
              { ...operation, scope: graph.scope },
            ]),
          );
        });
      pending.catch(() => loaded.delete(request));
      loaded.set(request, pending);
    }
    pending.then(
      (value) => current && setIndex(value),
      () => current && setIndex({}),
    );
    return () => {
      current = false;
    };
  }, [request]);
  return index;
}

const riskTone: Record<string, Tone> = {
  low: "neutral",
  medium: "warning",
  high: "danger",
};
const effectWords: string[] = [
  "email",
  "payment",
  "externalCall",
  "modelCall",
  "publication",
  "backgroundJob",
  "event",
];

/** The badges of one step; an operation without declared facts is announced as such. */
export default function OperationFacts({
  operation,
  known = true,
}: {
  operation?: PlannedOperation;
  known?: boolean;
}) {
  const t = useOperationFactsText();
  if (!operation)
    return known ? null : (
      <p className="operation-facts" role="note">
        <Badge tone="warning">{t("unknown")}</Badge>
      </p>
    );
  const { facts } = operation;
  const reversibility = !facts.writes
    ? t("readOnly")
    : facts.reversibility.kind === "compensatable"
      ? t("compensatable", { operation: facts.reversibility.by ?? "" })
      : t(
          facts.reversibility.kind === "irreversible"
            ? "irreversible"
            : "reversible",
        );
  return (
    <div
      className="operation-facts"
      role="group"
      aria-label={t("facts")}
      data-risk={facts.risk}
    >
      {operation.requiresApproval && (
        <Badge tone="warning">{t("approval")}</Badge>
      )}
      <Badge tone={riskTone[facts.risk] ?? "neutral"}>
        {t(`risk_${facts.risk}` as OperationFactsWord)}
      </Badge>
      <Badge
        tone={
          facts.writes && facts.reversibility.kind === "irreversible"
            ? "danger"
            : "neutral"
        }
      >
        {reversibility}
      </Badge>
      {facts.data.pii && <Badge>{t("pii")}</Badge>}
      {facts.data.money && <Badge>{t("money")}</Badge>}
      {facts.data.stock && <Badge>{t("stock")}</Badge>}
      {facts.effects
        .filter((effect) => effectWords.includes(effect))
        .map((effect) => (
          <Badge key={effect} tone={effect === "payment" ? "danger" : "accent"}>
            {t(effect as OperationFactsWord)}
          </Badge>
        ))}
      {facts.conditions.includes("sandbox") && <Badge>{t("sandbox")}</Badge>}
      {facts.conditions.includes("personalSession") && (
        <Badge>{t("personalSession")}</Badge>
      )}
      {facts.permissions.length > 0 && (
        <small>
          {t("permissions", { permissions: facts.permissions.join(", ") })}
        </small>
      )}
    </div>
  );
}

type ProgramReport = {
  scope: string;
  executed: boolean;
  unresolved: string[];
  steps: Array<{ index: number; dependencies: number[] }>;
};

/** The compiler returns structural dependencies. This read never submits an approval. */
export function ProgramReview({
  request,
  scope,
  steps,
}: {
  request: ApiRequestFn;
  scope: string;
  steps: ReadonlyArray<{ name: string; arguments_json: string }>;
}) {
  const t = useOperationFactsText();
  const [busy, setBusy] = useState(false);
  const [review, setReview] = useState<{
    input: typeof steps;
    report?: ProgramReport;
  }>();
  const current = review?.input === steps ? review : undefined;
  async function inspect() {
    setBusy(true);
    try {
      const answer = (await createApiClient(forApps(request)).call(
        "merchant.operations.compile",
        {
          program: {
            version: 1,
            scope,
            maxCalls: steps.length,
            steps: steps.map((step) => ({
              name: step.name,
              arguments: JSON.parse(step.arguments_json),
            })),
          },
        },
      )) as ProgramReport;
      if (
        answer?.executed !== false ||
        answer.scope !== scope ||
        !Array.isArray(answer.unresolved) ||
        answer.steps?.length !== steps.length ||
        !answer.steps.every((step) => Array.isArray(step.dependencies))
      )
        throw new Error();
      setReview({ input: steps, report: answer });
    } catch {
      setReview({ input: steps });
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="operation-facts" aria-live="polite">
      <Button type="button" disabled={busy} onClick={inspect}>
        {t("inspectProgram")}
      </Button>
      {current &&
        (current.report ? (
          <>
            <small>
              {t("planChecked", { count: String(current.report.steps.length) })}
            </small>
            {current.report.unresolved.length > 0 && (
              <Badge tone="warning">
                {t("externalInputs")} {current.report.unresolved.join(", ")}
              </Badge>
            )}
            {current.report.steps
              .filter((s) => s.dependencies.length)
              .map((s) => (
                <small key={s.index}>
                  {t("stepDepends", {
                    step: String(s.index + 1),
                    earlier: s.dependencies.map((n) => n + 1).join(", "),
                  })}
                </small>
              ))}
          </>
        ) : (
          <small>{t("programUnavailable")}</small>
        ))}
    </div>
  );
}
