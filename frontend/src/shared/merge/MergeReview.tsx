/** Documents of a proposal that were changed since it was made: what was merged, which protected parts stay and every place that waits for the person. */
import type { ReactNode } from "react";
import { Notice } from "../../kit/ui";
import { useMergeText } from "../i18n/merge-i18n";
import MergeConflicts from "./MergeConflicts";
import type { Met } from "./merge";
import type { MergeDecision } from "./useMergeDecision";
export default function MergeReview({
  decision,
  disabled,
  name,
  children,
}: {
  decision: Pick<MergeDecision, "documents" | "accepted"> & {
    choose: (key: string, pointers: string[], ai: boolean) => void;
  };
  disabled: boolean;
  /** The reader's name for an element of a document, for example the label of a section. */
  name?: (element: string, met: Met) => string | undefined;
  /** The control that sends the choices, where the caller's own approval button does not. */
  children?: ReactNode;
}) {
  const { m, kind } = useMergeText();
  if (!decision.documents.length) return null;
  return (
    <section aria-label={m("review")}>
      <Notice
        tone={decision.documents.some((d) => d.open) ? "warning" : "neutral"}
      >
        {m(decision.documents.some((d) => d.open) ? "waiting" : "merged")}
      </Notice>
      {decision.documents.map((met) => {
        const label = (element: string) => name?.(element, met);
        return (
          <article key={met.key} data-document={met.kind}>
            <p>
              <strong>{kind(met.kind)}</strong> <code>{met.id}</code>
            </p>
            {!!met.protected.length && (
              <p role="status">
                {m("protectedKept").replace(
                  "{parts}",
                  met.protected.map((id) => label(id) ?? id).join(", "),
                )}
              </p>
            )}
            <MergeConflicts
              kind={met.kind}
              conflicts={met.conflicts}
              accept={decision.accepted[met.key] ?? []}
              disabled={disabled}
              onChoose={(pointers, ai) =>
                decision.choose(met.key, pointers, ai)
              }
              name={label}
            />
          </article>
        );
      })}
      {children}
    </section>
  );
}
