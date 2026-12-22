/** Every place where a person and the AI changed the same part of an app. The person's value is selected until the reviewer decides otherwise. */
import { useId } from "react";
import { Button, Card, Stack } from "../../../../../frontend/src/kit/ui";
import {
  useAppReviewText,
  type AppReviewKey,
} from "../../../../../frontend/src/shared/i18n/app-review-i18n";
import { ManifestPath, ManifestValue } from "./AppProposalValues";
import type { Conflict } from "./useAppProposal";
const reasons: Record<Conflict["kind"], AppReviewKey> = {
  changed: "conflictChanged",
  removed: "conflictRemoved",
  restored: "conflictRestored",
  order: "conflictOrder",
};
export default function AppProposalConflicts({
  conflicts,
  accept,
  disabled,
  onChoose,
}: {
  conflicts: Conflict[];
  accept: string[];
  disabled: boolean;
  onChoose: (pointers: string[], ai: boolean) => void;
}) {
  const { r } = useAppReviewText(),
    name = useId();
  if (!conflicts.length) return null;
  const all = conflicts.map((c) => c.pointer);
  return (
    <Card
      level={4}
      title={`${r("conflicts")} (${conflicts.length})`}
      aria-label={r("conflicts")}
    >
      <p>{r("conflictsHint")}</p>
      {conflicts.length > 1 && (
        <Stack direction="row" wrap>
          <Button
            type="button"
            disabled={disabled}
            onClick={() => onChoose(all, false)}
          >
            {r("allMine")}
          </Button>
          <Button
            type="button"
            disabled={disabled}
            onClick={() => onChoose(all, true)}
          >
            {r("allAi")}
          </Button>
        </Stack>
      )}
      {conflicts.map((conflict) => (
        <fieldset key={conflict.pointer} disabled={disabled}>
          <legend>
            <ManifestPath pointer={conflict.pointer} />
          </legend>
          <p>{r(reasons[conflict.kind])}</p>
          {([false, true] as const).map((ai) => (
            <Stack as="label" direction="row" wrap key={String(ai)}>
              <input
                type="radio"
                name={`${name}:${conflict.pointer}`}
                checked={accept.includes(conflict.pointer) === ai}
                onChange={() => onChoose([conflict.pointer], ai)}
              />
              <strong>{r(ai ? "ai" : "mine")}</strong>
              <ManifestValue value={ai ? conflict.ai : conflict.human} />
            </Stack>
          ))}
        </fieldset>
      ))}
    </Card>
  );
}
