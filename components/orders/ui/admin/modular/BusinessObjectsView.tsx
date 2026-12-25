/** One business view of the modular workspace: the machines, meters, access rights, contracts or payouts the shop works with, each as a list of real records. */
import { useState } from "react";
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useActiveModels } from "./active-models";
import { DynamicModelWorkspace } from "./DynamicModelWorkspace";
import { useModularText, type BusinessViewId } from "./modular-i18n";
import RecordDirectory from "./RecordDirectory";
import type { RecordKind } from "./record-lists";

/** What a view lists, and the promises of an offer it belongs to. The Studio extension brings it into the sidebar for the same promises. */
/** The views that list records; the staff view arranges the same lists by what is to be done. */
export type RecordsViewId = Exclude<BusinessViewId, "staff">;
const views: Record<
  RecordsViewId,
  { kinds: RecordKind[]; commitments: string[] }
> = {
  reservations: {
    kinds: ["pools", "reservations", "rentals"],
    commitments: ["loan_and_return", "reserve_window"],
  },
  metering: { kinds: ["usage"], commitments: ["meter_usage"] },
  access: { kinds: ["entitlements"], commitments: ["grant_access"] },
  agreements: {
    kinds: ["agreements"],
    commitments: ["provide_service", "quote_agreement"],
  },
  settlements: { kinds: ["splits"], commitments: ["split_settlement"] },
};

export default function BusinessObjectsView({
  view,
  request,
  onOpenWorkspace,
  onOrder,
}: {
  view: RecordsViewId;
  request: RequestFn;
  onOpenWorkspace: () => void;
  onOrder?: (id: string) => void;
}) {
  const { m, viewName, viewHint } = useModularText();
  const active = useActiveModels(request);
  // The line whose records were asked for: its list starts over with that model.
  const [asked, setAsked] = useState<{
    kind: RecordKind;
    model: string;
    at: number;
  }>();
  // A step in one list can move another: a slot reserved from a resource is a new reservation.
  const [changes, setChanges] = useState(0);
  const { offers } = active;
  // The lists filter by every model that has records: the ones the shop runs, and its own offers beside them.
  const models = [
    ...active.models,
    ...offers.filter(({ id }) => !active.models.some((one) => one.id === id)),
  ];
  const promised = offers.some((model) =>
    model.offerPlan?.lines?.some((line) =>
      views[view].commitments.includes(line.commitment),
    ),
  );
  return (
    <div className="studio-page workbench operations">
      <div className="page-intro">
        <h1>{viewName(view)}</h1>
        <p>{viewHint(view)}</p>
        <Button
          type="button"
          tone="secondary"
          style={{ marginTop: "var(--vy-space-4)" }}
          onClick={onOpenWorkspace}
        >
          {m("openWorkspace")}
        </Button>
      </div>
      {active.status === "error" && (
        <Notice
          tone="danger"
          title={m("activeFailed")}
          action={
            <Button type="button" onClick={() => void active.refetch()}>
              {m("retry")}
            </Button>
          }
        >
          {active.error instanceof Error
            ? active.error.message
            : String(active.error)}
        </Notice>
      )}
      <Stack gap="6">
        {views[view].kinds.map((kind) => (
          <RecordDirectory
            key={asked?.kind === kind ? `${kind}:${asked.at}` : kind}
            kind={kind}
            request={request}
            models={models}
            initial={asked?.kind === kind ? { model: asked.model } : undefined}
            changes={changes}
            onChange={() => setChanges((count) => count + 1)}
            onOrder={onOrder}
          />
        ))}
        {promised && (
          <DynamicModelWorkspace
            models={offers}
            commitments={views[view].commitments}
            request={request}
            changes={changes}
            onOpen={(kind, model) =>
              setAsked((prior) => ({ kind, model, at: (prior?.at ?? 0) + 1 }))
            }
          />
        )}
      </Stack>
    </div>
  );
}
