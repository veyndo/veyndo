/** Opens the list of one kind of record in its business view, narrowed to what a figure or an offer line stands for. */
import type { Tab } from "../../../../../frontend/src/admin/shell/navigation";
import { openPinnedView } from "../../../../../frontend/src/shared/grid/pinned-view";
import type { GridCriteria } from "../../../../../frontend/src/shared/grid/types";
import type { RecordsViewId } from "./BusinessObjectsView";
import type { RecordKind } from "./record-lists";

export const viewOfKind: Record<RecordKind, RecordsViewId> = {
  rentals: "reservations",
  reservations: "reservations",
  pools: "reservations",
  usage: "metering",
  entitlements: "access",
  splits: "settlements",
  agreements: "agreements",
};

/** The name under which a kind's list picks up the criteria it was opened with. */
export const recordView = (kind: RecordKind) => `modularCommerce:${kind}`;

export function openRecords(
  selectTab: (tab: Tab, view?: string) => void,
  kind: RecordKind,
  criteria: GridCriteria = {},
) {
  openPinnedView(recordView(kind), JSON.stringify(criteria));
  selectTab("modularCommerce", viewOfKind[kind]);
}
