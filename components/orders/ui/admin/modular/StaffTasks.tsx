/** What the team does for the published offers: hand over, take back, let in and perform. Every list is the shop's own record list with the steps the member's role may take, in the page document the shop designed for its staff. */
import { useState } from "react";
import StudioSurface from "../../../../../extensions/apps/site-builder/storefront/StudioSurface";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { forApps } from "../../../../../frontend/src/shared/api/types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { GridCriteria } from "../../../../../frontend/src/shared/grid/types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { DynamicModelSummary } from "./DynamicModelWorkspace";
import { useModularText, type ModularWord } from "./modular-i18n";
import RecordDirectory from "./RecordDirectory";
import type { RecordKind } from "./record-lists";

/** A task of the team: the promise that brings it, the records it is about and the state they wait in. */
const tasks: {
  word: ModularWord;
  commitment: string;
  kind: RecordKind;
  waiting: GridCriteria;
}[] = [
  {
    word: "staffHandOver",
    commitment: "loan_and_return",
    kind: "rentals",
    waiting: { state: "reserved" },
  },
  {
    word: "staffTakeBack",
    commitment: "loan_and_return",
    kind: "rentals",
    waiting: { state: "handed_over" },
  },
  {
    word: "staffArrivals",
    commitment: "reserve_window",
    kind: "reservations",
    waiting: { state: "committed" },
  },
  {
    word: "staffAccess",
    commitment: "grant_access",
    kind: "entitlements",
    waiting: { state: "active" },
  },
  {
    word: "staffServices",
    commitment: "provide_service",
    kind: "agreements",
    waiting: { state: "open" },
  },
];

export default function StaffTasks({
  request,
  workspace,
  onOrder,
}: {
  request: RequestFn;
  workspace: string;
  onOrder: (id: string) => void;
}) {
  const { m, viewName, viewHint } = useModularText();
  const { locale } = useLocale();
  const active = useRead<{ models: DynamicModelSummary[] }>(
    request,
    "/api/merchant/commerce/models/active",
  );
  // A step in one list moves the record to the next one.
  const [changes, setChanges] = useState(0);
  const promised = new Set(
    active.data?.models.flatMap(
      (model) => model.offerPlan?.lines?.map((line) => line.commitment) ?? [],
    ),
  );
  const asked = tasks.filter((task) => promised.has(task.commitment));
  return (
    <div className="studio-page workbench operations">
      <div className="page-intro">
        <h1>{viewName("staff")}</h1>
        <p>{viewHint("staff")}</p>
      </div>
      {active.status === "error" && (
        <Notice tone="danger" title={m("activeFailed")} />
      )}
      <StudioSurface
        kind="staff"
        request={forApps(request)}
        workspace={workspace}
        channel="default"
        language={locale}
        sections={{
          tasks: (
            <Stack gap="6">
              {asked.map((task) => (
                <RecordDirectory
                  key={task.word}
                  kind={task.kind}
                  heading={m(task.word)}
                  request={request}
                  models={active.data?.models}
                  initial={task.waiting}
                  changes={changes}
                  onChange={() => setChanges((count) => count + 1)}
                  onOrder={onOrder}
                />
              ))}
              {active.data && !asked.length && (
                <p role="status">{m("staffNothing")}</p>
              )}
            </Stack>
          ),
        }}
      />
    </div>
  );
}
