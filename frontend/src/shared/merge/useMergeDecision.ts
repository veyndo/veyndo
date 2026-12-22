/** Sends work that saves documents. When the server answers that both sides changed the same place, the documents wait here for a person; their choices go back with the same request. */
import { useState } from "react";
import {
  decisions,
  openDocuments,
  type Accepted,
  type Decisions,
  type Met,
} from "./merge";
export type MergeDecision = {
  documents: Met[];
  accepted: Accepted;
  /** Records choices and returns all of them, for a caller that asks the server right away. */
  choose: (key: string, pointers: string[], ai: boolean) => Decisions;
  /** Runs the request with the given or, without one, no decisions. Returns undefined while documents wait for the person. */
  run: <T>(
    send: (merge?: Decisions) => Promise<T>,
    merge?: Decisions,
  ) => Promise<T | undefined>;
  /** What the person chose for the documents shown now. */
  chosen: () => Decisions;
  /** Shows documents a preview already returned. */
  show: (documents: Met[]) => void;
  clear: () => void;
};
/** Documents that were merged and saved, for showing what was decided; nothing can be chosen any more. */
export const settledMerge = (documents: Met[]) => ({
  documents: documents.map((met) => ({ ...met, open: false })),
  accepted: Object.fromEntries(
    documents.map((met) => [
      met.key,
      met.conflicts.filter((c) => c.accepted).map((c) => c.pointer),
    ]),
  ) as Accepted,
  choose: () => undefined,
});
export function useMergeDecision(): MergeDecision {
  const [documents, setDocuments] = useState<Met[]>([]),
    [accepted, setAccepted] = useState<Accepted>({});
  /** A choice survives only where the same document at the same revision is still asked about. */
  const show = (next: Met[]) => {
    setAccepted((old) =>
      Object.fromEntries(
        next
          .filter((met) =>
            documents.some(
              (was) => was.key === met.key && was.revision === met.revision,
            ),
          )
          .map((met) => [met.key, old[met.key] ?? []]),
      ),
    );
    setDocuments(next);
  };
  const clear = () => {
    setDocuments([]);
    setAccepted({});
  };
  return {
    documents,
    accepted,
    show,
    clear,
    chosen: () => decisions(documents, accepted),
    choose: (key, pointers, ai) => {
      const was = accepted[key] ?? [];
      const next = {
        ...accepted,
        [key]: ai
          ? [...new Set([...was, ...pointers])]
          : was.filter((pointer) => !pointers.includes(pointer)),
      };
      setAccepted(next);
      return decisions(documents, next);
    },
    run: async (send, merge) => {
      try {
        const value = await send(merge);
        clear();
        return value;
      } catch (error) {
        const open = openDocuments(error);
        if (!open) throw error;
        show(open);
        return undefined;
      }
    },
  };
}
