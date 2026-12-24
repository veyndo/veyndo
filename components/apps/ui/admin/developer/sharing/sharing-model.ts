/** The server's answers about capabilities shops of one installation share, and the decisions an owner sends back. */
import { contentText } from "../../../../../../frontend/src/shared/i18n/content-language";
import type { Standing } from "../release-reviews-model";

export type SharedKind = "app" | "flow" | "model";
/** An entry of the system index another shop offers. */
export type SharedEntry = {
  /** `shared.` and the id of the offer. */
  name: string;
  id: string;
  version: string;
  kind: SharedKind;
  availability: "shared";
  title: Record<string, string>;
  description: Record<string, string>;
  publisher: string;
  license: string;
  languages?: string[];
  digest: string;
};

export type Reason =
  | "unknownField"
  | "secret"
  | "shopValue"
  | "freeText"
  | "terms"
  | "webAddress"
  | "mailAddress"
  | "phoneNumber"
  | "accountNumber"
  | "randomValue"
  | "person"
  | "ownRecord"
  | "shopName"
  | "unreadable";
export type Choice = { as: "release" } | { as: "input"; name: string };
/** One place that waits for the owner. */
export type Finding = {
  pointer: string;
  reason: Reason;
  excerpt?: string;
  releasable: boolean;
  input?: string;
  choice?: Choice;
};
export type Decision = Pick<Finding, "pointer" | "reason"> & {
  choice: Choice;
};
/** A version this shop made itself. */
export type Source = {
  kind: SharedKind;
  id: string;
  version: string;
  name: string;
  title?: Record<string, string>;
};
/** What the owner writes for the other shops. */
export type Card = {
  title: Record<string, string>;
  description: Record<string, string>;
  publisher: string;
  license: string;
};
export type Reviews = {
  digest: string;
  releasable: boolean;
  reviews: Standing[];
};
export type Preview = {
  offer: {
    kind: SharedKind;
    source: string;
    version: string;
    digest: string;
    offerDigest: string;
    leaving: { pointer: string; class: string; value: unknown }[];
    stays: string[];
    findings: Finding[];
    inputs: Record<string, string>;
    languages?: string[];
    open: number;
  };
  reviews: Reviews;
};
/** What a model gives a partner of every payment, and the input under which the shop that takes it over names its own. */
export type Share = {
  model: string;
  input: string | null;
  role: string;
  shareBps: number;
};
/** What a shop sees of the version another one offers. */
export type Offer = {
  id: string;
  kind: SharedKind;
  name: string;
  version: string;
  digest: string;
  publisher: string;
  license: string;
  title: Record<string, string>;
  description: Record<string, string>;
  inputs: Record<string, string>;
  languages: string[] | null;
  offeredAt: string;
};
export type OwnOffer = Offer & {
  sourceId: string;
  sourceVersion: string;
  state: "shared" | "withdrawn";
};
/** A version this shop took over. */
export type Taken = {
  id: string;
  capability: string;
  kind: SharedKind;
  name: string;
  version: string;
  publisher: string;
  license: string;
  title: Record<string, string>;
  environment: string;
  targetId: string;
  openInputs: string[];
  takenAt: string;
  withdrawn: boolean;
};
export type Sharing = { offers: OwnOffer[]; taken: Taken[] };

/** The licence of a definition states what an offer has to repeat; without one the owner chooses. */
export const LICENSES = [
  "MIT",
  "Apache-2.0",
  "BSD-3-Clause",
  "AGPL-3.0-or-later",
  "LicenseRef-Proprietary",
];

/** Replaces the decision about one place; without a choice the place is open again. */
export function decide(
  decisions: Decision[],
  { pointer, reason }: Finding,
  choice?: Choice,
): Decision[] {
  const others = decisions.filter(
    (d) => d.pointer !== pointer || d.reason !== reason,
  );
  return choice ? [...others, { pointer, reason, choice }] : others;
}
/** A name for an input the server accepts, from the place where the value stood. */
export function inputName(finding: Finding, taken: string[]): string {
  const kind = (finding.input ?? "value")
    .replace(/([A-Z])/g, "_$1")
    .toLowerCase();
  let name = kind;
  for (let n = 2; taken.includes(name); n++) name = `${kind}_${n}`;
  return name;
}
/** What holds an offer back, by reason, in the order the server names them. */
export function byReason(findings: Finding[]): [Reason, Finding[]][] {
  const groups = new Map<Reason, Finding[]>();
  for (const finding of findings)
    groups.set(finding.reason, [
      ...(groups.get(finding.reason) ?? []),
      finding,
    ]);
  return [...groups];
}
/** A value as one line of text. */
export const shown = (value: unknown) =>
  typeof value === "string" ? value : JSON.stringify(value);
/** A text of another shop in the wanted language, or in any it has. */
export const words = (texts: Record<string, string>, locale: string) =>
  contentText(texts, locale, "en-GB") || (Object.values(texts)[0] ?? "");
/** The card without languages nobody wrote. */
export function filled(card: Card): Card {
  const written = (texts: Record<string, string>) =>
    Object.fromEntries(Object.entries(texts).filter(([, text]) => text.trim()));
  return {
    ...card,
    title: written(card.title),
    description: written(card.description),
  };
}
