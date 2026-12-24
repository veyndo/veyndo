/** Which pieces came back to the shop, how many of them go into the stock again and what becomes of their price; the order itself says what is possible. */
import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  Button,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";

export type Pieces = { id: string; quantity: number };
/** Pieces of an article the order offers, and how many of them the stock can take. */
export type OfferedPieces = Pieces & { restock: number };
export type Refund = "none" | "owed" | "paid";
/** What the merchant recorded. Pieces are named only when they are asked for. */
export type RecordedGoods = {
  positions?: Pieces[];
  restock: Pieces[];
  refund?: Refund;
};
/** What the price of the pieces means for the buyer, in minor units: what is still to be paid back, and what is not owed any more. */
export type Quote = { refundMinor: number; creditMinor: number };

const whole = (typed: string, most: number) => {
  const pieces = typed.trim() === "" ? 0 : Number(typed);
  return Number.isInteger(pieces) && pieces >= 0 && pieces <= most
    ? pieces
    : undefined;
};
const named = (pieces: Pieces[]) => pieces.filter((part) => part.quantity > 0);

export default function GoodsBack({
  offered,
  label,
  asksPieces,
  refunds = [],
  busy,
  confirm,
  money,
  revision,
  quote,
  onRecord,
}: {
  offered: OfferedPieces[];
  label: (id: string) => string;
  /** Whether the merchant says how many pieces are back; otherwise all of them are. */
  asksPieces: boolean;
  /** How their price can be settled now. */
  refunds?: Refund[];
  busy: boolean;
  confirm: string;
  money: (minor: number) => string;
  /** The state of the order the amounts belong to; after a change they are asked for again. */
  revision?: number;
  /** Asks the server what a refund of these pieces comes to. */
  quote?: (pieces: Pieces[]) => Promise<Quote>;
  onRecord: (goods: RecordedGoods) => Promise<boolean>;
}) {
  const { o } = useOperationsText();
  const [back, setBack] = useState<Record<string, string>>({});
  const [stock, setStock] = useState<Record<string, string>>({});
  const [refund, setRefund] = useState<Refund>("none");
  const [quoted, setQuoted] = useState<{ about: string; quote: Quote }>();
  const [unquoted, setUnquoted] = useState("");
  const rows = offered.map((part) => {
    const quantity = asksPieces
      ? whole(back[part.id] ?? "0", part.quantity)
      : part.quantity;
    const most = Math.min(part.restock, quantity ?? 0);
    // Pieces go back into the stock unless the merchant leaves some out.
    const typed = stock[part.id] ?? String(most);
    return { part, quantity, most, typed, restock: whole(typed, most) };
  });
  const valid = rows.every(
    (row) => row.quantity !== undefined && row.restock !== undefined,
  );
  const pieces = named(
    rows.map((row) => ({ id: row.part.id, quantity: row.quantity ?? 0 })),
  );
  const about = JSON.stringify({ revision, pieces });
  const asked = valid && pieces.length > 0 && refund !== "none";
  const ask = useRef(quote);
  ask.current = quote;
  useEffect(() => {
    if (!asked) return;
    let current = true;
    setUnquoted("");
    ask
      .current?.(JSON.parse(about).pieces)
      .then((quote) => current && setQuoted({ about, quote }))
      .catch((error: Error) => current && setUnquoted(error.message));
    return () => {
      current = false;
    };
  }, [asked, about]);
  const known = asked && quoted?.about === about ? quoted.quote : undefined;
  const refundWords: Record<Refund, string> = {
    none: o("refundNone"),
    owed: o("refundOwed"),
    paid: o("refundPaid"),
  };
  return (
    <Stack
      as="form"
      gap="4"
      onSubmit={async (event: FormEvent) => {
        event.preventDefault();
        const done = await onRecord({
          ...(asksPieces ? { positions: pieces, refund } : {}),
          restock: named(
            rows.map((row) => ({
              id: row.part.id,
              quantity: row.restock ?? 0,
            })),
          ),
        });
        if (!done) return;
        setBack({});
        setStock({});
        setRefund("none");
      }}
    >
      <p>{o("goodsBackHint")}</p>
      {rows.map(({ part, quantity, most, typed, restock }) => (
        <fieldset className="shipment-split-editor" key={part.id}>
          <legend>
            <strong>{label(part.id)}</strong>
          </legend>
          {asksPieces && (
            <Field
              label={`${o("piecesBack")} (≤ ${part.quantity})`}
              error={quantity === undefined ? o("piecesInvalid") : undefined}
            >
              <TextInput
                type="number"
                inputMode="numeric"
                min={0}
                max={part.quantity}
                step={1}
                disabled={busy}
                value={back[part.id] ?? "0"}
                onChange={(event) =>
                  setBack({ ...back, [part.id]: event.target.value })
                }
              />
            </Field>
          )}
          {part.restock > 0 && (
            <Field
              label={`${o("piecesIntoStock")} (≤ ${most})`}
              error={restock === undefined ? o("piecesInvalid") : undefined}
            >
              <TextInput
                type="number"
                inputMode="numeric"
                min={0}
                max={most}
                step={1}
                disabled={busy}
                value={typed}
                onChange={(event) =>
                  setStock({ ...stock, [part.id]: event.target.value })
                }
              />
            </Field>
          )}
        </fieldset>
      ))}
      {asksPieces && refunds.length > 0 && (
        <Field label={o("priceOfGoods")}>
          <Select
            value={refund}
            disabled={busy}
            onChange={(event) => setRefund(event.target.value as Refund)}
          >
            {(["none", ...refunds] as Refund[]).map((choice) => (
              <option key={choice} value={choice}>
                {refundWords[choice]}
              </option>
            ))}
          </Select>
        </Field>
      )}
      {asked && (
        <div role="status">
          {known && known.refundMinor > 0 && (
            <p>
              {o("returnRefund")}: <strong>{money(known.refundMinor)}</strong>
            </p>
          )}
          {known && known.creditMinor > 0 && (
            <p>
              {o("returnCredit")}: <strong>{money(known.creditMinor)}</strong>
            </p>
          )}
          {known && !known.refundMinor && !known.creditMinor && (
            <p>{o("nothingToRefund")}</p>
          )}
        </div>
      )}
      {asked && unquoted && <Notice tone="danger">{o(unquoted)}</Notice>}
      <Button
        type="submit"
        tone="primary"
        disabled={busy || !valid || pieces.length === 0 || (asked && !known)}
      >
        {confirm}
      </Button>
    </Stack>
  );
}
