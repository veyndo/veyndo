/** Studio route of the mandates: all of them, one with its uses, or the form of a new or changed one. */
import { useState } from "react";
import {
  Button,
  Card,
  EmptyState,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { childPath, withQuery } from "../../../../../frontend/src/kit/api";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import MandateEditor from "./MandateEditor";
import MandateFacts, { useMandateNames } from "./MandateFacts";
import MandateUses from "./MandateUses";
import {
  MANDATES,
  NEW_MANDATE,
  type MandateDetail,
  type MandateList,
} from "./mandate-model";
import { useMandateText } from "./mandates-i18n";
import "../../../../../frontend/src/shared/history/history.css";

type Reading = {
  status: string;
  error?: unknown;
  refetch: () => Promise<unknown>;
};

/** Shown until a read has an answer: that it runs, or why it failed. */
function Waiting({ reading }: { reading: Reading }) {
  const { m } = useMandateText();
  if (reading.status !== "error") return <Spinner label={m("loading")} />;
  return (
    <Notice
      tone="danger"
      title={m("failed")}
      action={
        <Button type="button" onClick={() => void reading.refetch()}>
          {m("retry")}
        </Button>
      }
    >
      {reading.error instanceof Error
        ? reading.error.message
        : String(reading.error)}
    </Notice>
  );
}

/** Mandates in the order of the server, and the page after them. */
function Mandates({
  list,
  request,
  onShow,
}: {
  list: MandateList;
  request: RequestFn;
  onShow: (id: string) => void;
}) {
  const { m } = useMandateText();
  const names = useMandateNames(list);
  const [open, setOpen] = useState(false);
  const further = useRead<MandateList>(
    request,
    open && list.nextCursor
      ? withQuery(MANDATES, { after: list.nextCursor })
      : null,
  );
  return (
    <Stack gap="3">
      {list.elements.map((mandate) => (
        <Card
          key={mandate.id}
          title={
            <button
              type="button"
              className="entity-link"
              onClick={() => onShow(mandate.id)}
            >
              {names.person(mandate.principalId)}
            </button>
          }
        >
          <MandateFacts mandate={mandate} list={list} />
        </Card>
      ))}
      {list.nextCursor &&
        (further.data ? (
          <Mandates list={further.data} request={request} onShow={onShow} />
        ) : open ? (
          <Waiting reading={further} />
        ) : (
          <Button type="button" onClick={() => setOpen(true)}>
            {m("more")}
          </Button>
        ))}
    </Stack>
  );
}

function MandatePage({
  id,
  list,
  currencies,
  request,
  onAll,
}: {
  id: string;
  list: MandateList;
  currencies: string[];
  request: RequestFn;
  onAll: () => void;
}) {
  const { m } = useMandateText();
  const names = useMandateNames(list);
  const [editing, setEditing] = useState(false);
  const reading = useRead<MandateDetail>(request, childPath(MANDATES, id));
  const detail = reading.data;
  if (!detail || reading.status === "error")
    return (
      <Stack gap="3">
        <Waiting reading={reading} />
        <Stack direction="row">
          <Button type="button" onClick={onAll}>
            {m("all")}
          </Button>
        </Stack>
      </Stack>
    );
  const { mandate } = detail;
  return (
    <>
      <div className="page-intro">
        <h1>{editing ? m("editTitle") : names.person(mandate.principalId)}</h1>
        {!editing && (
          <Stack direction="row" gap="2">
            <Button
              type="button"
              tone="primary"
              onClick={() => setEditing(true)}
            >
              {m("edit")}
            </Button>
            <Button type="button" onClick={onAll}>
              {m("all")}
            </Button>
          </Stack>
        )}
      </div>
      {editing ? (
        <MandateEditor
          key={mandate.revision}
          id={id}
          mandate={mandate}
          list={list}
          currencies={currencies}
          request={request}
          onClose={() => setEditing(false)}
          onSaved={() => setEditing(false)}
        />
      ) : (
        <Stack gap="4">
          <Card>
            <MandateFacts mandate={mandate} list={list} />
          </Card>
          <Card title={m("uses")} aria-label={m("uses")}>
            <MandateUses detail={detail} list={list} request={request} />
          </Card>
        </Stack>
      )}
    </>
  );
}

export default function MandatesRoute() {
  const { liveRequest, access, view, selectTab } = useStudio();
  const { m } = useMandateText();
  // Like the team they are given to, mandates belong to the live shop; a stage copies none.
  const request = liveRequest;
  const reading = useRead<MandateList>(request, MANDATES, { version: access });
  const money = useRead<{
    defaultCurrency?: string;
    availableCurrencies?: { code: string }[];
  }>(request, "/store-api/currencies");
  const [fresh, setFresh] = useState(() => `m-${crypto.randomUUID()}`);
  const list = reading.data;
  const show = (id?: string) => selectTab("mandates", id);
  if (!list || reading.status === "error" || money.status === "loading")
    return (
      <div className="studio-page workbench operations">
        <Waiting reading={reading} />
      </div>
    );
  const currencies = [
    ...new Set(
      [
        money.data?.defaultCurrency,
        ...(money.data?.availableCurrencies ?? []).map(({ code }) => code),
      ].filter((code): code is string => !!code),
    ),
  ];
  return (
    <div className="studio-page workbench operations">
      {view === NEW_MANDATE ? (
        <>
          <div className="page-intro">
            <h1>{m("create")}</h1>
            <p>{m("hint")}</p>
          </div>
          <MandateEditor
            id={fresh}
            list={list}
            currencies={currencies}
            request={request}
            onClose={() => show()}
            onSaved={() => {
              setFresh(`m-${crypto.randomUUID()}`);
              show(fresh);
            }}
          />
        </>
      ) : view ? (
        <MandatePage
          key={view}
          id={view}
          list={list}
          currencies={currencies}
          request={request}
          onAll={() => show()}
        />
      ) : (
        <>
          <div className="page-intro">
            <h1>{m("title")}</h1>
            <p>{m("hint")}</p>
            <Button
              type="button"
              tone="primary"
              onClick={() => show(NEW_MANDATE)}
            >
              {m("create")}
            </Button>
          </div>
          {list.elements.length ? (
            <Mandates list={list} request={request} onShow={show} />
          ) : (
            <EmptyState title={m("empty")}>{m("emptyHint")}</EmptyState>
          )}
        </>
      )}
    </div>
  );
}
