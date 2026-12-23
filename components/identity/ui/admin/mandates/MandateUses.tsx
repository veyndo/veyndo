/** What a mandate was used for, newest first and page by page: the action, its subject, the amount and who approved it. */
import { useState } from "react";
import { Button, Notice, Spinner } from "../../../../../frontend/src/kit/ui";
import { childPath, withQuery } from "../../../../../frontend/src/kit/api";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useMandateNames } from "./MandateFacts";
import {
  MANDATES,
  type MandateDetail,
  type MandateList,
  type MandateUse,
} from "./mandate-model";
import { useMandateText } from "./mandates-i18n";

function Rows({ uses, list }: { uses: MandateUse[]; list: MandateList }) {
  const { m, verbName } = useMandateText();
  const names = useMandateNames(list);
  /** The holder of the mandate an action ran under, when it is another one that rests on this. */
  const under = (id: string) => {
    const holder = list.elements.find((one) => one.id === id)?.principalId;
    return holder ? names.person(holder) : id;
  };
  return uses.map((use) => (
    <tr key={use.id}>
      <td>{names.moment(use.recordedAtEpochSecs)}</td>
      <td>
        {verbName(use.verb)}
        {use.underMandateId && (
          <>
            <br />
            <small>
              {m("usedBy")}: {under(use.underMandateId)}
            </small>
          </>
        )}
        {use.approverPrincipalId && (
          <>
            <br />
            <small>
              {m("approvedWith")}: {names.person(use.approverPrincipalId)}
            </small>
          </>
        )}
      </td>
      <td>
        <code>{use.subject}</code>
      </td>
      <td>{names.amount(use.amountMinor, use.unit)}</td>
    </tr>
  ));
}

/** The page after a cursor, and the way to the one behind it. */
function Further({
  id,
  after,
  list,
  request,
}: {
  id: string;
  after: string;
  list: MandateList;
  request: RequestFn;
}) {
  const { m } = useMandateText();
  const [open, setOpen] = useState(false);
  const page = useRead<MandateDetail>(
    request,
    open ? withQuery(childPath(MANDATES, id), { after }) : null,
  );
  if (page.data)
    return (
      <>
        <Rows uses={page.data.uses} list={list} />
        {page.data.nextCursor && (
          <Further
            id={id}
            after={page.data.nextCursor}
            list={list}
            request={request}
          />
        )}
      </>
    );
  return (
    <tr>
      <td colSpan={4}>
        {page.status === "error" ? (
          <Notice
            tone="danger"
            title={m("failed")}
            action={
              <Button type="button" onClick={() => void page.refetch()}>
                {m("retry")}
              </Button>
            }
          />
        ) : open ? (
          <Spinner label={m("loading")} />
        ) : (
          <Button type="button" onClick={() => setOpen(true)}>
            {m("more")}
          </Button>
        )}
      </td>
    </tr>
  );
}

export default function MandateUses({
  detail,
  list,
  request,
}: {
  detail: MandateDetail;
  list: MandateList;
  request: RequestFn;
}) {
  const { m } = useMandateText();
  if (!detail.uses.length) return <p>{m("noUses")}</p>;
  return (
    <div className="history-comparison">
      <table>
        <thead>
          <tr>
            {(["when", "actions", "subject", "amount"] as const).map((word) => (
              <th key={word} scope="col">
                {m(word)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <Rows uses={detail.uses} list={list} />
          {detail.nextCursor && (
            <Further
              id={detail.mandate.id}
              after={detail.nextCursor}
              list={list}
              request={request}
            />
          )}
        </tbody>
      </table>
    </div>
  );
}
