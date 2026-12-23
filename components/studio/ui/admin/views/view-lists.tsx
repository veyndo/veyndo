/** Every list a view can show, with the columns of its own directory and plain names for its filters, orders, steps and losses. */
import { useProductColumns } from "../../../../catalog/ui/admin/catalog/product-columns";
import { useCustomerColumns } from "../../../../customers/ui/admin/customers/customer-columns";
import { usePermissionText } from "../../../../identity/ui/admin/team/permission-i18n";
import { permissionScopes } from "../../../../identity/ui/admin/team/permission-i18n";
import {
  recordHeading,
  useRecordColumns,
  type RecordTools,
} from "../../../../orders/ui/admin/modular/record-columns";
import type { RecordKind } from "../../../../orders/ui/admin/modular/record-lists";
import { useModularText } from "../../../../orders/ui/admin/modular/modular-i18n";
import { useRecordText } from "../../../../orders/ui/admin/modular/record-i18n";
import { useOrderColumns } from "../../../../orders/ui/admin/orders/order-columns";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useGridText } from "../../../../../frontend/src/shared/grid/grid-i18n";
import type { GridColumn } from "../../../../../frontend/src/shared/grid/types";
import { useCatalogText } from "../../../../../frontend/src/shared/i18n/catalog-i18n";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import {
  appFieldId,
  appFieldOf,
  type AppFieldLabel,
  type AppFieldValue,
  type FilterValue,
  type LostPart,
  type SourceOffer,
  type ViewDefinition,
} from "./view-model";
import { useLossText, useViewText } from "./views-i18n";

/** The lists whose entries open a page of their own, with the Studio area of that page. */
export const entryArea = {
  orders: "orders",
  customers: "customers",
  products: "productData",
} as const;
type Native = keyof typeof entryArea;
export const isNative = (source: string): source is Native =>
  source in entryArea;

const silent: RecordTools = {
  number: (id) => id,
  order: (id) => id,
  party: (id) => id,
  steps: () => null,
  withheld: [],
};

type List = {
  key: (row: any) => string;
  columns: GridColumn<any>[];
};

export function useViewLists({
  source,
  mainLocale,
  offer,
  fields = [],
  request,
  tools = silent,
  onOpen = () => {},
}: {
  source: string;
  mainLocale: string;
  /** What the list offers now; it names the groups, categories and channels of the shop. */
  offer?: SourceOffer;
  /** The app fields in use, with the names the server sends for them. */
  fields?: { id: string; label: AppFieldLabel | null }[];
  /** Reads the names of the order states; without it a state keeps the name its rows bring. */
  request?: RequestFn;
  tools?: RecordTools;
  onOpen?: (key: string) => void;
}) {
  const v = useViewText();
  const { partName, reason, dayName } = useLossText();
  const { locale, date } = useLocale();
  const { m, stateName, modelName } = useModularText();
  const { r, riskName, stepName } = useRecordText();
  const { o } = useOperationsText();
  const { g } = useGridText();
  const { c } = useCatalogText();
  const right = usePermissionText();
  const localized = (label: unknown) => {
    const names = (label ?? {}) as Record<string, unknown>;
    const plain = Object.fromEntries(
      Object.entries(names).map(([language, name]) => [
        language,
        typeof name === "string"
          ? name
          : (name as { name?: string } | null)?.name,
      ]),
    );
    return contentText(plain, locale, mainLocale);
  };
  const choiceName = (filter: string, value: string) =>
    localized(
      offer?.filters
        .find((one) => one.name === filter)
        ?.choices?.find((choice) => choice.value === value)?.label,
    );
  const orders = useOrderColumns(
    source === "orders" ? request : undefined,
    onOpen,
  );
  const customers = useCustomerColumns(
    (id) => choiceName("group", id) || id,
    onOpen,
  );
  const products = useProductColumns(
    (id) => choiceName("categoryId", id),
    onOpen,
  );
  const records = useRecordColumns(tools);
  const native: Record<Native, List> = {
    orders: { key: (row) => row.id, columns: orders.columns },
    customers: { key: (row) => row.email, columns: customers },
    products: { key: (row) => row.id, columns: products },
  };
  const list: List | undefined = isNative(source)
    ? native[source]
    : (records[source as RecordKind] as List | undefined);

  const fieldLabel = (label: AppFieldLabel | null | undefined) =>
    [label?.entity, label?.field]
      .map((names) => contentText(names ?? {}, locale, mainLocale))
      .filter(Boolean)
      .join(" · ");
  const fieldName = (id: string) => {
    const known =
      fields.find((field) => field.id === id) ??
      offer?.appFields?.find((field) => field.id === id);
    const named = appFieldOf(id);
    return (
      fieldLabel(known?.label) || (named ? `${named.field} (${named.app})` : id)
    );
  };
  const columnName = (id: string) =>
    appFieldOf(id)
      ? fieldName(id)
      : (list?.columns.find((column) => column.id === id)?.label ?? id);
  const listName = (name: string) =>
    name === "orders" || name === "customers"
      ? o(name)
      : name === "products"
        ? c("products")
        : name in recordHeading
          ? m(recordHeading[name as RecordKind])
          : name;
  const filterNames: Record<string, string> = {
    model: r("filterModel"),
    state: r("filterState"),
    risk: r("filterRisk"),
    due: r("filterEnd"),
    query: v("contains"),
    search: v("contains"),
    paymentState: g("payment"),
    deliveryState: g("delivery"),
    placed: v("placed"),
    from: g("from"),
    to: g("to"),
    channelId: g("channel"),
    group: o("group"),
    guest: v("guests"),
    active: v("active"),
    categoryId: c("categories"),
    lowStock: c("lowStock"),
  };
  const filterName = (name: string) =>
    appFieldOf(name) ? fieldName(name) : (filterNames[name] ?? name);
  /** One word of a filter as a person would say it. */
  const wordName = (filter: string, word: string) => {
    const named = choiceName(filter, word);
    if (named) return named;
    if (filter === "due" || filter === "placed") return dayName(word);
    if (filter === "risk") return riskName(word);
    if (filter === "paymentState" || filter === "deliveryState")
      return orders.progressName(word);
    if (filter === "state")
      return source === "orders" ? orders.stateName(word) : stateName(word);
    if (filter === "model")
      return word === "active"
        ? r("everyActive")
        : word === "unassigned"
          ? r("unassigned")
          : modelName(word);
    return word;
  };
  const valueName = (filter: string, value: FilterValue): string => {
    if (typeof value === "boolean") return v(value ? "yes" : "no");
    if (Array.isArray(value))
      return (value as (string | AppFieldValue)[])
        .map((one) =>
          typeof one === "string"
            ? wordName(filter, one)
            : `${fieldName(appFieldId(one))}: ${
                typeof one.value === "boolean"
                  ? v(one.value ? "yes" : "no")
                  : one.value
              }`,
        )
        .join(", ");
    if (filter === "from" || filter === "to") return date(value);
    return wordName(filter, value);
  };
  const orderName = (by: string) =>
    ({ created: v("recorded"), start: v("start"), end: r("filterEnd") })[by] ??
    columnName(by);

  /** What a definition is narrowed to and ordered by, as short sentences. */
  const facts = (view: ViewDefinition) => [
    ...Object.entries(view.filter).map(([name, value]) =>
      name === "appFilter"
        ? valueName(name, value)
        : `${filterName(name)}: ${valueName(name, value)}`,
    ),
    ...(view.order
      ? [
          `${orderName(view.order.by)}: ${v(
            view.order.direction === "desc" ? "descending" : "ascending",
          )}`,
        ]
      : []),
  ];

  const lostName = (lost: LostPart) =>
    ({
      source: () => listName(lost.name),
      filter: () => filterName(lost.name),
      column: () => columnName(lost.name),
      order: () => orderName(lost.name),
      action: () => stepName(lost.name),
      role: () => lost.name,
      sentence: () => lost.name,
    })[lost.part]();
  /** Why a part is missing, in one sentence that names it. */
  const lostText = (lost: LostPart) => {
    const about = lost.about ?? "";
    if (lost.part === "sentence")
      return lost.reason === "ai"
        ? reason("noAi")
        : reason("sentenceRight", { about: right(about) });
    if (lost.part === "role") return reason("role");
    const word =
      lost.part === "filter" && about ? wordName(lost.name, about) : "";
    const why = {
      right: permissionScopes.includes(about)
        ? reason("right", { about: right(about) })
        : reason("appRight", { about }),
      app: reason("app", { about }),
      model:
        lost.part === "source"
          ? reason("modelSource")
          : reason("modelFilter", { about: word || about }),
      unknown: word
        ? reason(lost.kept ? "keptWord" : "lostWord", { about: word })
        : reason("unknown"),
      role: reason("role"),
      ai: reason("noAi"),
    }[lost.reason];
    return `${partName(lost.part)} ${lostName(lost)}: ${why}`;
  };
  return {
    list,
    listName,
    columnName,
    filterName,
    wordName,
    orderName,
    stepName,
    fieldName,
    localized,
    facts,
    lostName,
    lostText,
  };
}
export type ViewLists = ReturnType<typeof useViewLists>;
