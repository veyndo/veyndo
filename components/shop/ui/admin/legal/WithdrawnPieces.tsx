/** Which pieces of an order a withdrawal covers: everything that is left, or a number of single articles read from the order itself. */
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { Field, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import { useLegalText } from "../../../../../frontend/src/shared/i18n/legal-i18n";

type Line = {
  id: string;
  referencedId?: string;
  label: string;
  quantity: number;
};
type Piece = { id: string; label: string; quantity: number };
/** The number entered for each article. */
export type Pieces = Record<string, string>;

/** What the review sends: the articles with at least one whole piece. */
export const positionsOf = (pieces: Pieces) =>
  Object.entries(pieces)
    .map(([id, entered]) => ({ id, quantity: Number(entered) }))
    .filter(({ quantity }) => Number.isInteger(quantity) && quantity > 0);

const articleOf = (line: Line) => line.referencedId ?? line.id;
const settled = ["withdrawn", "returned"];

/** The pieces that are still part of the order, by article. What is lent, booked or granted goes back with the whole order. */
function left(order: any): Piece[] {
  if (order?.returns?.some((entry: any) => entry.whole)) return [];
  // The promises of an order follow its lines.
  const sold: Line[] = (order?.lineItems ?? []).filter(
    (_: Line, index: number) =>
      (order.obligations?.[index]?.fulfilment?.kind ?? "shipment") ===
      "shipment",
  );
  const parcels: any[] = order?.deliveries ?? [];
  const returns: any[] = order?.returns ?? [];
  const pieces = (parts: any[], id: string): number =>
    parts
      .filter((part) => part.id === id)
      .reduce((sum, part) => sum + part.quantity, 0);
  return [...new Map(sold.map((line) => [articleOf(line), line]))]
    .map(([id, line]) => {
      const packed = parcels.some((parcel) =>
        parcel.positions?.some((part: any) => part.id === id),
      );
      // A digital article is in no parcel: what was withdrawn of it is only in the returns.
      const quantity = packed
        ? pieces(
            parcels
              .filter((parcel) => !settled.includes(parcel.state))
              .flatMap((parcel) => parcel.positions ?? []),
            id,
          ) -
          pieces(
            returns
              .flatMap((entry) => entry.coming ?? [])
              .filter(
                (part) => !settled.includes(parcels[part.deliveryIndex]?.state),
              ),
            id,
          )
        : line.quantity -
          pieces(
            returns.flatMap((entry) => entry.positions ?? []),
            id,
          );
      return { id, quantity, label: line.label ?? id };
    })
    .filter(({ quantity }) => quantity > 0);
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
