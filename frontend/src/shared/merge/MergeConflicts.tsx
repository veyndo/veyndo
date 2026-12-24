/** Every place where a person and a proposal changed the same part of a document, with both values. The person's value is selected until they decide otherwise. One view for apps, pages, flows, rules and every other kind. */
import { useId } from "react";
import { Button, Card, Stack } from "../../kit/ui";
import { useMergeText, type MergeKey } from "../i18n/merge-i18n";
import { DocumentPath, DocumentValue } from "./DocumentValues";
import type { Conflict, DocumentKind } from "./merge";
const reasons: Record<Conflict["kind"], MergeKey> = {
  changed: "conflictChanged",
  removed: "conflictRemoved",
  restored: "conflictRestored",
  order: "conflictOrder",
};
/** What the two sides are called: a person and the AI, a saved version and an unsaved draft, the live shop and its sandbox, the shop now and before a release, or the shop and the origin of its business. */
export type Sides = "proposal" | "draft" | "live" | "release" | "origin";
const wording: Record<
  Sides,
  Record<"title" | "hint" | "mine" | "ai" | "allMine" | "allAi", MergeKey>
> = {
  proposal: {
    title: "conflicts",
    hint: "conflictsHint",
    mine: "mine",
    ai: "ai",
    allMine: "allMine",
    allAi: "allAi",
  },
  draft: {
    title: "draftConflicts",
    hint: "draftConflictsHint",
    mine: "savedSide",
    ai: "draftSide",
    allMine: "allSaved",
    allAi: "allDraft",
  },
  live: {
    title: "liveConflicts",
    hint: "liveConflictsHint",
    mine: "liveSide",
    ai: "sandboxSide",
    allMine: "allLive",
    allAi: "allSandbox",
  },
  release: {
    title: "releaseConflicts",
    hint: "releaseConflictsHint",
    mine: "nowSide",
    ai: "beforeSide",
    allMine: "allNow",
    allAi: "allBefore",
  },
  origin: {
    title: "originConflicts",
    hint: "originConflictsHint",
    mine: "hereSide",
    ai: "originSide",
    allMine: "allMine",
    allAi: "allOrigin",
  },
};
export default function MergeConflicts({
  kind,
  conflicts,
  accept,
  disabled,
  onChoose,
  sides = "proposal",
  name,
  value,
}: {
  kind: DocumentKind;
  conflicts: Conflict[];
  /** Pointers of the places given to the proposal. */
  accept: string[];
  disabled: boolean;
  onChoose: (pointers: string[], ai: boolean) => void;
  sides?: Sides;
  name?: (element: string) => string | undefined;
  /** The reader's words for the value at a place, for example a price in its currency. */
  value?: (pointer: string, one: unknown) => string | undefined;
}) {
  const { m } = useMergeText(),
    group = useId(),
    words = wording[sides];
  if (!conflicts.length) return null;
  const all = conflicts.map((c) => c.pointer);
  const worded = (pointer: string, one: unknown) =>
    value?.(pointer, one) ?? one;
  return (
    <Card
      level={4}
      title={`${m(words.title)} (${conflicts.length})`}
      aria-label={m(words.title)}
    >
      <p>{m(words.hint)}</p>
      {conflicts.length > 1 && (
        <Stack direction="row" wrap>
          <Button
            type="button"
            disabled={disabled}
            onClick={() => onChoose(all, false)}
          >
            {m(words.allMine)}
          </Button>
          <Button
            type="button"
            disabled={disabled}
            onClick={() => onChoose(all, true)}
          >
            {m(words.allAi)}
          </Button>
        </Stack>
      )}
      {conflicts.map((conflict) => (
        <fieldset key={conflict.pointer} disabled={disabled}>
          <legend>
            <DocumentPath kind={kind} pointer={conflict.pointer} name={name} />
          </legend>
          {sides === "proposal" && <p>{m(reasons[conflict.kind])}</p>}
          {conflict.terms && <p>{m("termsWait")}</p>}
          {([false, true] as const).map((ai) => (
            <Stack as="label" direction="row" wrap key={String(ai)}>
              <input
                type="radio"
                name={`${group}:${conflict.pointer}`}
                checked={accept.includes(conflict.pointer) === ai}
                onChange={() => onChoose([conflict.pointer], ai)}
              />
              <strong>{m(ai ? words.ai : words.mine)}</strong>
              <DocumentValue
                value={worded(
                  conflict.pointer,
                  ai ? conflict.ai : conflict.human,
                )}
              />
            </Stack>
          ))}
        </fieldset>
      ))}
    </Card>
  );
}
