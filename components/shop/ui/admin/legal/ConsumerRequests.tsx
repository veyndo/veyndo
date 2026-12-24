/** Permission-scoped consumer request queue and optimistic, recorded review actions; the review of a withdrawal can name its order, single pieces of it and goods that are back already. */
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import {
  Button,
  Checkbox,
  Field,
  Notice,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useLegalText,
  type LegalWord,
} from "../../../../../frontend/src/shared/i18n/legal-i18n";
import type { ConsumerRequest } from "../../../../../frontend/src/shared/legal/legal-types";
import WithdrawnPieces, { positionsOf, type Pieces } from "./WithdrawnPieces";
export default function ConsumerRequests({
  request,
  canWrite,
}: {
  request: RequestFn;
  canWrite: boolean;
}) {
  const { l } = useLegalText();
  const [selected, setSelected] = useState(""),
    [note, setNote] = useState(""),
    [state, setState] = useState("in_review"),
    [order, setOrder] = useState(""),
    [pieces, setPieces] = useState<Pieces>(),
    [goodsHere, setGoodsHere] = useState(false),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const rowsPath = "/api/merchant/legal/requests";
  const rowsRead = useRead(request, rowsPath);
  const setReadRows = useSetRead(request);
  const rows: ConsumerRequest[] = rowsRead.data?.elements ?? [];
  const rowsLoadError = (rowsRead.error as Error | undefined)?.message;

  const load = () => request(rowsPath).then((v) => setReadRows(rowsPath, v));
  const row = rows.find((r) => r.id === selected);
  const accepts =
    row?.kind === "withdrawal" && state === "completed" && !!order.trim();
  const positions = accepts && pieces ? positionsOf(pieces) : undefined;
  return (
    <div className="legal-request-list">
      {(error || rowsLoadError) && (
        <Notice tone="danger">{error || rowsLoadError}</Notice>
      )}
      {!rows.length && <p>{l("emptyRequests")}</p>}
      <div className="legal-request-master">
        {rows.map((r) => (
          <button
            key={r.id}
            aria-pressed={selected === r.id}
            onClick={() => {
              setSelected(r.id);
              setNote(r.data.reviewNote ?? "");
              setState("in_review");
              setOrder(r.data.orderNumber ?? "");
              setPieces(undefined);
              setGoodsHere(false);
            }}
          >
            <strong>{r.data.name ?? l("erasedPerson")}</strong>
            <span>
              {l(r.kind as LegalWord)} · {l(r.state as LegalWord)}
            </span>
            <small>{r.data.receivedAt}</small>
          </button>
        ))}
      </div>
      {row && (
        <form
          className="legal-request-detail"
          onSubmit={async (e) => {
            e.preventDefault();
            if (!canWrite || busy) return;
            setBusy(true);
            setError("");
            try {
              await request(
                `/api/merchant/legal/requests/${row.id}`,
                {
                  revision: row.revision,
                  state,
                  note,
                  ...(row.kind === "withdrawal" && order.trim()
                    ? { orderReference: order.trim() }
                    : {}),
                  ...(positions && { positions }),
                  ...(accepts && goodsHere && { goodsReceived: true }),
                },
                "PUT",
              );
              await load();
            } catch (e) {
              setError((e as Error).message);
            } finally {
              setBusy(false);
            }
          }}
        >
          <h3>{row.data.reference || row.data.name || l("erasedPerson")}</h3>
          {row.data.email && (
            <a href={`mailto:${row.data.email}`}>{row.data.email}</a>
          )}
          {row.data.identityVerified && row.state !== "completed" && (
            <Notice>{l("addressProven")}</Notice>
          )}
          <p>{row.data.message}</p>
          <small>
            {row.salesChannelId} · #{row.revision}
          </small>
          <Field label={l("reviewNote")}>
            <TextArea
              disabled={!canWrite || busy}
              required
              value={note}
              maxLength={6000}
              onChange={(e) => setNote(e.target.value)}
            />
          </Field>
          {row.kind === "withdrawal" && (
            <Field label={l("reviewOrder")} hint={l("reviewOrderHint")}>
              <TextInput
                disabled={!canWrite || busy}
                value={order}
                maxLength={128}
                onChange={(e) => {
                  setOrder(e.target.value);
                  if (pieces) setPieces({});
                }}
              />
            </Field>
          )}
          <select
            aria-label={l("requests")}
            disabled={!canWrite || busy}
            value={state}
            onChange={(e) => setState(e.target.value)}
          >
            {["in_review", "completed", "declined"].map((s) => (
              <option key={s} value={s}>
                {l(s as LegalWord)}
              </option>
            ))}
          </select>
          {accepts && (
            <>
              <Checkbox
                label={l("withdrawnPieces")}
                disabled={!canWrite || busy}
                checked={!!pieces}
                onChange={(e) => setPieces(e.target.checked ? {} : undefined)}
              />
              {pieces && (
                <WithdrawnPieces
                  request={request}
                  reference={order.trim()}
                  value={pieces}
                  disabled={!canWrite || busy}
                  onChange={setPieces}
                />
              )}
              <Checkbox
                label={l("goodsHere")}
                disabled={!canWrite || busy}
                checked={goodsHere}
                onChange={(e) => setGoodsHere(e.target.checked)}
              />
            </>
          )}
          <Button
            tone="primary"
            type="submit"
            disabled={
              !canWrite ||
              busy ||
              !note.trim() ||
              (positions && !positions.length)
            }
          >
            {l("reviewSave")}
          </Button>
        </form>
      )}
    </div>
  );
}
