/** Readable values of an app definition for a reviewer: where a value lives, what it is, and which source lines changed. */
import { Fragment } from "react";
import { Stack } from "../../../../../frontend/src/kit/ui";
import { useAppReviewText } from "../../../../../frontend/src/shared/i18n/app-review-i18n";
import { describePointer, sourceDiff, type SourceLine } from "./app-proposal";
/** `Views › main › Elements › intro › Title › de`; identifiers stay as the definition spells them. */
export function ManifestPath({ pointer }: { pointer: string }) {
  const { member } = useAppReviewText();
  return (
    <span>
      {describePointer(pointer).map((part, i) => {
        const word = part.element ? undefined : member(part.text);
        return (
          <Fragment key={i}>
            {i > 0 && <span aria-hidden="true"> › </span>}
            {word ? <span>{word}</span> : <code>{part.text}</code>}
          </Fragment>
        );
      })}
    </span>
  );
}
const scalar = (value: unknown) =>
  ["string", "number", "boolean"].includes(typeof value);
export function ManifestValue({ value }: { value: unknown }) {
  const { r } = useAppReviewText();
  if (value == null || value === "") return <em>{r("nothing")}</em>;
  if (typeof value === "string" && value.includes("\n"))
    return <pre>{value}</pre>;
  if (scalar(value)) return <span dir="auto">{String(value)}</span>;
  if (Array.isArray(value) && value.every(scalar))
    return <span dir="auto">{value.join(", ")}</span>;
  if (!Array.isArray(value) && Object.values(value).every(scalar))
    return (
      <Stack as="span" gap="1">
        {Object.entries(value).map(([key, item]) => (
          <span key={key}>
            <code>{key}</code> <span dir="auto">{String(item)}</span>
          </span>
        ))}
      </Stack>
    );
  return <pre>{JSON.stringify(value, null, 2)}</pre>;
}
/** Unchanged runs collapse to a count so that a small change in a long component is easy to find. */
function folded(lines: SourceLine[]) {
  const context = 3;
  const near = lines.map((_, i) =>
    lines
      .slice(Math.max(0, i - context), i + context + 1)
      .some((line) => line.kind !== "same"),
  );
  const out: (SourceLine | number)[] = [];
  lines.forEach((line, i) => {
    if (near[i]) out.push(line);
    else if (typeof out.at(-1) === "number")
      out[out.length - 1] = (out.at(-1) as number) + 1;
    else out.push(1);
  });
  return out;
}
const marks = { same: "  ", added: "+ ", removed: "- " };
export function SourceDiff({
  before,
  after,
}: {
  before: string;
  after: string;
}) {
  const { r } = useAppReviewText();
  return (
    <pre aria-label={r("sourceChanges")}>
      {folded(sourceDiff(before, after)).map((line, i) =>
        typeof line === "number" ? (
          <div key={i}>
            <small>
              {r("unchangedLines").replace("{count}", String(line))}
            </small>
          </div>
        ) : (
          <div key={i}>
            <span aria-hidden="true">{marks[line.kind]}</span>
            {line.kind === "same" ? (
              line.text
            ) : line.kind === "added" ? (
              <ins>{line.text}</ins>
            ) : (
              <del>{line.text}</del>
            )}
          </div>
        ),
      )}
    </pre>
  );
}
