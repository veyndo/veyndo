/** The answers of the server's document merge: places both sides changed, documents that wait for a person, and the decisions sent back. The browser never merges; it shows this and returns choices. */
import tables from "../../../../fixtures/document-identity.json";
/** The kinds of document the shared identity table describes. */
export type DocumentKind =
  | "app"
  | "page"
  | "flow"
  | "rule"
  | "promotion"
  | "channel"
  | "record"
  | "product"
  | "category"
  | "settings"
  | "company"
  | "whole";
/** A place both sides changed. The person's value stays unless `accepted` gives it to the proposal. */
export type Conflict = {
  pointer: string;
  kind: "changed" | "removed" | "restored" | "order";
  human: unknown;
  ai: unknown;
  accepted: boolean;
  /** A price, a tax or an agreement: such a place is never put together from two sides. */
  terms?: boolean;
};
/** One document of a proposal as it meets the version that is saved now. */
export type Met = {
  key: string;
  kind: DocumentKind;
  id: string;
  /** The saved revision the merge was made with; decisions name it. */
  revision: number;
  /** The revision the proposal started from. */
  started: number;
  document?: unknown;
  conflicts: Conflict[];
  /** Protected parts the proposal wanted to change; they stay. */
  protected: string[];
  open: boolean;
};
export type Side = "mine" | "ai";
export type Decisions = Record<
  string,
  { revision: number; decisions: Record<string, Side> }
>;
/** The places given to the proposal, by document key. */
export type Accepted = Record<string, string[]>;
/** The same choices with these places of one document given to the proposal, or left with the person's value. */
export const given = (
  accepted: Accepted,
  key: string,
  pointers: string[],
  other: boolean,
): Accepted => {
  const others = (accepted[key] ?? []).filter((one) => !pointers.includes(one));
  return { ...accepted, [key]: other ? [...others, ...pointers] : others };
};
/** The documents of a refusal that waits for a person, or undefined for every other failure. */
export function openDocuments(error: unknown): Met[] | undefined {
  const documents = (error as { documents?: Met[] } | null)?.documents;
  return documents?.length ? documents : undefined;
}
/** Every shown place with the side the person chose, bound to the revision they looked at. */
export function decisions(documents: Met[], accepted: Accepted): Decisions {
  return Object.fromEntries(
    documents.map((met) => [
      met.key,
      {
        revision: met.revision,
        decisions: Object.fromEntries(
          met.conflicts.map((c): [string, Side] => [
            c.pointer,
            accepted[met.key]?.includes(c.pointer) ? "ai" : "mine",
          ]),
        ),
      },
    ]),
  );
}
export const pointerParts = (pointer: string) =>
  pointer
    .split("/")
    .slice(1)
    .map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
/** Which parts of a pointer name a member of the document and which an element of a list. */
export function describePointer(kind: DocumentKind, pointer: string) {
  const { identity } = tables[kind];
  let list = false;
  return pointerParts(pointer).map((text) => {
    const element = list;
    list = !element && text in identity;
    return { text, element };
  });
}
