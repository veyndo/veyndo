/** Which pieces of an order a withdrawal covers: everything that is left, or a number of single articles read from the order itself. */
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { Field, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import { useLegalText } from "../../../../../frontend/src/shared/i18n/legal-i18n";

type Line = { id: string; referencedId?: string; label: string };
type Piece = { id: string; label: string; quantity: number };
/** The number entered for each article. */
export type Pieces = Record<string, string>;

/** What the review sends: the articles with at least one whole piece. */
export const positionsOf = (pieces: Pieces) =>
  Object.entries(pieces)
    .map(([id, entered]) => ({ id, quantity: Number(entered) }))
    .filter(({ quantity }) => Number.isInteger(quantity) && quantity > 0);

/** The pieces that are still part of the order, by article. */
function left(order: any): Piece[] {
  const lines: Line[] = order?.lineItems ?? [];
  const found = new Map<string, number>();
  for (const parcel of order?.deliveries ?? []) {
    if (["withdrawn", "returned"].includes(parcel.state)) continue;
    for (const { id, quantity } of parcel.positions ?? [])
      found.set(id, (found.get(id) ?? 0) + quantity);
  }
  for (const entry of order?.returns ?? [])
    for (const { id, quantity, deliveryIndex } of entry.coming ?? [])
      if (order.deliveries[deliveryIndex]?.state !== "returned")
        found.set(id, (found.get(id) ?? 0) - quantity);
  return [...found]
    .filter(([, quantity]) => quantity > 0)
    .map(([id, quantity]) => ({
      id,
      quantity,
      label:
        lines.find((line) => line.referencedId === id || line.id === id)
          ?.label ?? id,
    }));
}

export default function WithdrawnPieces({
  request,
  reference,
  value,
  disabled,
  onChange,
}: {
  request: RequestFn;
  /** The order number the reviewer entered. */
  reference: string;
  value: Pieces;
  disabled: boolean;
  onChange: (value: Pieces) => void;
}) {
  const { l } = useLegalText();
  const matches = useRead(
    request,
    `/api/merchant/orders?limit=10&query=${encodeURIComponent(reference)}`,
  );
  const match = matches.data?.elements?.find(
    (order: any) => order.orderNumber === reference || order.id === reference,
  );
  const order = useRead(
    request,
    match ? `/api/merchant/orders/${match.id}` : undefined,
  );
  const failed = (matches.error ?? order.error) as Error | undefined;
  if (failed) return <Notice tone="danger">{failed.message}</Notice>;
  if (matches.data && !match)
    return <Notice tone="danger">{l("withdrawnOrderMissing")}</Notice>;
  return (
    <fieldset>
      <legend>{l("withdrawnPiecesHint")}</legend>
      {left(order.data).map((piece) => (
        <Field key={piece.id} label={`${piece.label} (≤ ${piece.quantity})`}>
          <TextInput
            type="number"
            min={0}
            max={piece.quantity}
            step={1}
            disabled={disabled}
            value={value[piece.id] ?? ""}
            onChange={(e) => onChange({ ...value, [piece.id]: e.target.value })}
          />
        </Field>
      ))}
    </fieldset>
  );
}
