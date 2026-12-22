/** Where a value lives in a document and what it is, readable for the person who decides about it. */
import { Fragment } from "react";
import { Stack } from "../../kit/ui";
import { useMergeText } from "../i18n/merge-i18n";
import { describePointer, type DocumentKind } from "./merge";
/** `Views › main › Elements › intro › Title › de`; identifiers stay as the document spells them unless `name` knows a better one. The empty pointer is the whole document. */
export function DocumentPath({
  kind,
  pointer,
  name,
}: {
  kind: DocumentKind;
  pointer: string;
  /** The reader's name for an element, for example the label of a section. */
  name?: (element: string) => string | undefined;
}) {
  const { member, kind: document } = useMergeText();
  if (!pointer) return <span>{document(kind)}</span>;
  return (
    <span>
      {describePointer(kind, pointer).map((part, i) => {
        const word = part.element ? name?.(part.text) : member(kind, part.text);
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
export function DocumentValue({ value }: { value: unknown }) {
  const { m } = useMergeText();
  if (value == null || value === "") return <em>{m("nothing")}</em>;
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
