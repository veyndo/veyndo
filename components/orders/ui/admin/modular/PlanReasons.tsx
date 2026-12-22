/** Why the server has no plan for a business model, cause by cause, and what a plan leaves out. The reasons are the server's; nothing is decided here. */
import { useEffect, useRef } from "react";
import { Notice } from "../../../../../frontend/src/kit/ui";
import { usePlanText } from "./plan-i18n";

/** One cause of a refused plan as the server states it. */
export type PlanReason = {
  code: string;
  capabilityId: string;
  message?: string;
  requiredBy?: string;
};
/** The causes a failed request carries; none for any other error. */
export function planReasons(error: unknown): PlanReason[] {
  const stated = (error as { reasons?: unknown } | undefined)?.reasons;
  return Array.isArray(stated)
    ? stated.filter(
        (reason): reason is PlanReason =>
          typeof reason?.code === "string" &&
          typeof reason.capabilityId === "string",
      )
    : [];
}

export function PlanReasons({ reasons }: { reasons: PlanReason[] }) {
  const { p, reason: explain } = usePlanText();
  const shown = useRef<HTMLDivElement>(null);
  // The button that asked for the plan can be far below on this long page.
  useEffect(() => {
    shown.current?.scrollIntoView?.({ block: "center" });
  }, [reasons]);
  if (!reasons.length) return null;
  return (
    <div ref={shown}>
      <Notice tone="danger" title={p("refused")}>
        <ul>
          {reasons.map((reason) => (
            <li
              key={[reason.code, reason.capabilityId, reason.requiredBy].join()}
            >
              {explain(reason.code, reason.capabilityId)}{" "}
              {reason.requiredBy &&
                p("requiredBy", { capability: reason.requiredBy })}{" "}
              {reason.message && (
                <small>
                  <code>{reason.message}</code>
                </small>
              )}
            </li>
          ))}
        </ul>
      </Notice>
    </div>
  );
}

/** Operations the model names and this shop cannot run. They are reported, never offered. */
export function NotOffered({ operations }: { operations?: string[] }) {
  const { p } = usePlanText();
  return operations?.length ? (
    <Notice tone="warning">
      {p("notOffered", { operations: operations.join(", ") })}
    </Notice>
  ) : null;
}
