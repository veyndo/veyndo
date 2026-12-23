/** One page of a view in the shared grid: the chosen columns of the list itself and the steps the server offers for each entry. */
import { useState } from "react";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { extensionColumns } from "../../../../../frontend/src/shared/grid/extension-columns";
import type { GridColumn } from "../../../../../frontend/src/shared/grid/types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import RecordActions from "../../../../orders/ui/admin/modular/RecordActions";
import { useModularText } from "../../../../orders/ui/admin/modular/modular-i18n";
import { usePartyName } from "../../../../orders/ui/admin/modular/partner-companies";
import { useRecordText } from "../../../../orders/ui/admin/modular/record-i18n";
import type { Offer } from "../../../../orders/ui/admin/modular/record-lists";
import LostParts from "./LostParts";
import {
  appFieldOf,
  type LostPart,
  type SourceOffer,
  type ViewPage,
} from "./view-model";
import { isNative, useViewLists } from "./view-lists";

export type Paging = {
  loading: boolean;
  error?: string;
  next?: string;
  previous?: boolean;
  onNext?: () => void;
  onFirst?: () => void;
  onRefresh: () => void;
};

export default function ViewGrid({
  id,
  title,
  page,
  paging,
  mainLocale,
  offer,
  request,
  onOpen,
  onTakeOut,
}: {
  id: string;
  title: string;
  page: ViewPage;
  paging: Paging;
  mainLocale: string;
  offer?: SourceOffer;
  request: RequestFn;
  /** Opens an entry: an order by its id, a customer by the address, a product by its id. */
  onOpen: (area: "orders" | "customers" | "products", key: string) => void;
  onTakeOut?: (lost: LostPart) => void;
}) {
  const { locale } = useLocale();
  const { m } = useModularText();
  const { r } = useRecordText();
  const [done, setDone] = useState("");
  const { source } = page;
  const numbers = page.orderNumbers ?? {};
  const numberOf = (order: string) => numbers[order] || order;
  const party = usePartyName(request, source === "splits");
  const lists = useViewLists({
    source,
    mainLocale,
    offer,
    fields: page.columns,
    request,
    onOpen: (key) => isNative(source) && onOpen(source, key),
    tools: {
      number: numberOf,
      order: (order) =>
        !order ? (
          m("noOrder")
        ) : order in numbers ? (
          <button
            type="button"
            className="entity-link"
            aria-label={r("openOrder", { number: numberOf(order) })}
            onClick={() => onOpen("orders", order)}
          >
            {numberOf(order)}
          </button>
        ) : (
          numberOf(order)
        ),
      party,
      steps: (offers: Offer[], name) => (
        <RecordActions
          offers={offers}
          name={name}
          request={request}
          onDone={(step) => {
            setDone(r("done", { step: `${step} (${name})` }));
            paging.onRefresh();
          }}
          onStale={paging.onRefresh}
        />
      ),
      withheld: page.withheld ?? [],
    },
  });
  const added = extensionColumns(page.elements, locale);
  const shown = page.columns.map((column) => column.id);
  const steps = page.works.actions.length > 0;
  /** The steps of a share stand next to it; a view without the shares names whose step it is. */
  const ofShares = (row: any): Offer[] =>
    shown.includes("shares")
      ? []
      : (row.shares ?? []).flatMap((share: { actions?: Offer[] }) =>
          (share.actions ?? []).map((offer) => ({
            ...offer,
            subject: party(String(offer.arguments.partyId ?? "")),
          })),
        );
  // The order is part of the view, so its headings do not sort; an app field keeps its name on a page without values.
  const columns: GridColumn<any>[] = [
    ...(lists.list?.columns ?? []).map((column) => ({
      ...column,
      sort: undefined,
      render:
        column.id === "actions"
          ? (row: any) =>
              column.render({
                ...row,
                actions: [...(row.actions ?? []), ...ofShares(row)],
              })
          : column.render,
    })),
    ...page.columns
      .filter((column) => appFieldOf(column.id))
      .map((column) => ({
        id: column.id,
        label: lists.fieldName(column.id),
        render: (row: Record<string, unknown>) =>
          added.find((one) => one.id === column.id)?.render(row) ?? "—",
      })),
  ];
  const readable = !page.lost.some(
    (lost) => lost.part === "source" && !lost.kept,
  );
  return (
    <Stack gap="3">
      <LostParts lost={page.lost} lists={lists} onTakeOut={onTakeOut} />
      {done && <Notice tone="positive">{done}</Notice>}
      {page.payoutProvider === false && !!page.total && (
        <Notice tone="warning">{r("noProvider")}</Notice>
      )}
      {readable && lists.list && (
        <AgenticGrid
          id={`view.${id}`}
          title={title}
          columns={columns}
          shown={steps ? [...shown, "actions"] : shown}
          rows={page.elements}
          rowKey={lists.list.key}
          onRow={
            isNative(source)
              ? (row) => onOpen(source, lists.list!.key(row))
              : undefined
          }
          searchable={false}
          total={page.total}
          {...paging}
          // The filters belong to the view and are named above it, so the grid offers none of its own.
          criteria={{}}
          onCriteria={() => {}}
          onRefresh={() => {
            setDone("");
            paging.onRefresh();
          }}
        />
      )}
    </Stack>
  );
}
