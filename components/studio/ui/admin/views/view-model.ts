/** The typed form of a saved view, what the server says about one, and the changes the editor makes to it. */
import type { RecordPage } from "../../../../orders/ui/admin/modular/record-lists";
import {
  contentText,
  type LocalizedText,
} from "../../../../../frontend/src/shared/i18n/content-language";

/** One exact value of a field an app adds to the record. */
export type AppFieldValue = {
  app: string;
  entity: string;
  field: string;
  value: string | number | boolean;
};
export type FilterValue = string | boolean | string[] | AppFieldValue[];
export type ViewDefinition = {
  source: string;
  filter: Record<string, FilterValue>;
  columns: string[];
  order?: { by: string; direction: "asc" | "desc" } | null;
  actions: string[];
};
/** What the assistant makes of a sentence: a draft nobody has saved yet. */
export type DescribedView = { title: string; definition: ViewDefinition };

/** A part of a view that is gone or changed, with its reason. */
export type LostPart = {
  part:
    "source" | "filter" | "column" | "order" | "action" | "role" | "sentence";
  name: string;
  reason: "right" | "model" | "app" | "role" | "ai" | "unknown";
  /** The value of a filter, the right or the app the reason is about. */
  about?: string;
  /** The part still does what it says, for the records there are. */
  kept: boolean;
};

export type ViewSummary = {
  id: string;
  titles: Record<string, string>;
  source: string;
  sharedRole: string | null;
  own: boolean;
  /** Whether it belongs into the navigation of this person. */
  forMe: boolean;
  mayChange: boolean;
  mayRemove: boolean;
  revision: number;
};
export type ViewList = {
  elements: ViewSummary[];
  mayShare: boolean;
  mainLocale: string;
  locales: string[];
  lost: LostPart[];
};
export type ViewPage = Partial<
  Pick<
    RecordPage,
    "total" | "orderNumbers" | "withheld" | "payoutProvider" | "nextCursor"
  >
> & {
  source: string;
  columns: { id: string; label: AppFieldLabel | null }[];
  works: ViewDefinition;
  lost: LostPart[];
  elements: Record<string, unknown>[];
  /** Missing in the preview of a draft. */
  view?: ViewSummary & { definition: ViewDefinition };
};

export type AppFieldLabel = { entity?: LocalizedText; field?: LocalizedText };
export type AppField = {
  id: string;
  label: AppFieldLabel;
  kind: string;
  indexed: boolean;
  choices?: { value: string; label?: LocalizedText }[];
};
export type FilterOffer = {
  name: string;
  entry: "word" | "words" | "text" | "date" | "flag" | "fields";
  choices?: { value: string; label?: unknown }[];
};
/** A list a person can put into a view, with everything they can choose of it now. */
export type SourceOffer = {
  name: string;
  filters: FilterOffer[];
  columns: { id: string }[];
  orders: string[];
  actions: { id: string }[];
  resting: boolean;
  appFields?: AppField[];
};
export type ViewSources = {
  sources: SourceOffer[];
  /** The roles a view can be shared with, each with its name in the languages of the shop. */
  roles: { id: string; name: Record<string, string> | null }[];
  lost: LostPart[];
};

/** The address of the editor for a view that does not exist yet; no id of a view reads like it. */
export const NEW_VIEW = "new-view";
export const newViewId = () =>
  `view_${crypto.randomUUID().replaceAll("-", "").slice(0, 20)}`;

export const timeZone = () =>
  Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";

/** The title in the member's language, else in the main one, else in any the view has. */
export const viewTitle = (
  titles: Record<string, string>,
  locale: string,
  mainLocale: string,
) =>
  contentText(titles, locale, mainLocale) || (Object.values(titles)[0] ?? "");

/** A view of a list as it starts by hand: its first columns, everything in it, nothing offered. */
export const startingView = (offer: SourceOffer): ViewDefinition => ({
  source: offer.name,
  filter: {},
  columns: offer.columns.slice(0, 6).map((column) => column.id),
  order: null,
  actions: [],
});

const isEmpty = (value: FilterValue | undefined) =>
  value === undefined ||
  value === "" ||
  (Array.isArray(value) && !value.length);

/** The definition narrowed by one more value; an empty one takes the filter out. */
export function narrowed(
  view: ViewDefinition,
  name: string,
  value: FilterValue | undefined,
): ViewDefinition {
  const filter = { ...view.filter };
  if (isEmpty(value)) delete filter[name];
  else filter[name] = value!;
  return { ...view, filter };
}

export const toggled = (names: string[], name: string) =>
  names.includes(name) ? names.filter((one) => one !== name) : [...names, name];

/** A column one place earlier or later. */
export function moved(names: string[], name: string, by: -1 | 1) {
  const from = names.indexOf(name);
  const to = from + by;
  if (from < 0 || to < 0 || to >= names.length) return names;
  const next = [...names];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

export const appFieldId = (value: AppFieldValue) =>
  `app:${value.app}:${value.entity}:${value.field}`;
/** The app, record and field an id names. */
export function appFieldOf(id: string) {
  const [prefix, app, entity, field] = id.split(":");
  return prefix === "app" && field ? { app, entity, field } : undefined;
}
export const appFieldValues = (view: ViewDefinition) =>
  (view.filter.appFilter ?? []) as AppFieldValue[];

/** The definition without a lost part. */
export function without(view: ViewDefinition, lost: LostPart): ViewDefinition {
  if (lost.part === "column")
    return {
      ...view,
      columns: view.columns.filter((column) => column !== lost.name),
    };
  if (lost.part === "action")
    return {
      ...view,
      actions: view.actions.filter((action) => action !== lost.name),
    };
  if (lost.part === "order") return { ...view, order: null };
  if (lost.part !== "filter") return view;
  if (appFieldOf(lost.name))
    return narrowed(
      view,
      "appFilter",
      appFieldValues(view).filter((value) => appFieldId(value) !== lost.name),
    );
  const value = view.filter[lost.name];
  return narrowed(
    view,
    lost.name,
    Array.isArray(value)
      ? (value as string[]).filter((word) => word !== lost.about)
      : undefined,
  );
}

let pending: { view: DescribedView; expires: number } | undefined;
/** Tells an open editor that another draft arrived. */
export const DESCRIBED = "veyndo.views.described";
/** Hands a described view to the editor. It lives in this page only and is never stored by itself. */
export function openDescribed(view: DescribedView) {
  pending = { view, expires: Date.now() + 60_000 };
  window.dispatchEvent(new Event(DESCRIBED));
}
export function takeDescribed(): DescribedView | undefined {
  const taken = pending;
  pending = undefined;
  return taken && taken.expires > Date.now() ? taken.view : undefined;
}
