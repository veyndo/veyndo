/** Which source lines of an app definition changed, for a reviewer. */
import { useAppReviewText } from "../../../../../frontend/src/shared/i18n/app-review-i18n";
import { sourceDiff, type SourceLine } from "./app-proposal";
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
