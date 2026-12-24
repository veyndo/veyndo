/** What came or comes back of an order: every return with its pieces, money and stock, goods the buyer brings back, and money the shop paid back without a provider. */
import { useState } from "react";
import {
  formatMinorUnits,
  minorUnitDigits,
} from "../../../../../frontend/src/kit/api";
import {
  Badge,
  Button,
  Card,
  Field,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import { minorAmount } from "../../../../../frontend/src/shared/money/typed-values";
import GoodsBack, {
  type OfferedPieces,
  type Pieces,
  type Quote,
  type RecordedGoods,
  type Refund,
} from "./GoodsBack";
import type { OrderAction } from "./OrderWorkflow";

type OrderReturn = {
  id: string;
  state: string;
  whole: boolean;
  /** What was withdrawn; empty when the goods came back and their contract stands. */
  positions: Pieces[];
  /** What comes or came back, by the parcel it left with. */
  coming?: Pieces[];
  creditMinor: number;
  refundMinor: number;
  /** What went into the stock, once somebody decided that. */
  restocked?: Pieces[];
};
/** A step about goods that are back, with the pieces the stock can take. */
type GoodsAction = OrderAction & {
  positions?: OfferedPieces[];
  refunds?: Refund[];
};

export default function OrderReturns({
  order,
  busy,
  canEdit,
  onRecord,
  onQuote,
  onRefunded,
}: {
  order: any;
  busy: boolean;
  canEdit: boolean;
  onRecord: (action: OrderAction, goods?: RecordedGoods) => Promise<boolean>;
  /** What a refund of these pieces comes to. */
  onQuote: (action: OrderAction, pieces: Pieces[]) => Promise<Quote>;
  onRefunded: (action: OrderAction, amountMinor: number) => void;
}) {
  const { o, locale } = useOperationsText();
  const currency: string = order.cart.price.currency ?? "EUR";
  const digits = minorUnitDigits(currency);
  const actions: GoodsAction[] = order.workflow?.actions ?? [];
  const refund = actions.find((a) => a.amountMinor !== undefined);
  const brought = actions.find((a) => a.id === "goods_back");
  const most = refund?.amountMinor ?? 0;
  const [typed, setTyped] = useState<string>();
  const [open, setOpen] = useState(false);
  const returns: OrderReturn[] = order.returns ?? [];
  if (!returns.length && !refund && !brought) return null;
  const money = (minor: number) => formatMinorUnits(minor, currency, locale);
  const label = (id: string) =>
    order.lineItems?.find(
      (item: any) => item.referencedId === id || item.id === id,
    )?.label ?? id;
  const count = (pieces: Pieces[]) =>
    pieces.reduce((sum, part) => sum + part.quantity, 0);
  const entered = typed ?? (most / 10 ** digits).toFixed(digits);
  const amount = minorAmount(entered, digits);
  const possible = amount !== undefined && amount > 0 && amount <= most;
  return (
    <Card level={2} title={o("returnsTitle")}>
      {returns.map((entry) => {
        const step = actions.find((a) => a.returnId === entry.id);
        const shown = entry.positions?.length
          ? entry.positions
          : (entry.coming ?? []);
        return (
          <div className="orders-package" key={entry.id}>
            <div className="section-heading">
              <strong>{o("return")}</strong>
              <Badge>{o(entry.state)}</Badge>
            </div>
            {entry.whole && <p>{o("wholeWithdrawal")}</p>}
            <ul className="shipment-positions">
              {shown.map((position, index) => (
                <li key={`${position.id}-${index}`}>
                  <span>{label(position.id)}</span>
                  <strong>{`×\u00a0${position.quantity}`}</strong>
                </li>
              ))}
            </ul>
            {entry.refundMinor > 0 && (
              <p>
                {o("priceOfGoods")}: <strong>{money(entry.refundMinor)}</strong>
              </p>
            )}
            {entry.creditMinor > 0 && (
              <p>
                {o("returnCredit")}: <strong>{money(entry.creditMinor)}</strong>
              </p>
            )}
            {entry.restocked && (
              <p>
                {o("piecesInStock")}: <strong>{count(entry.restocked)}</strong>
              </p>
            )}
            {canEdit &&
              step &&
              (step.positions ? (
                <GoodsBack
                  offered={step.positions}
                  label={label}
                  asksPieces={false}
                  busy={busy || !step.enabled}
                  confirm={
                    step.state === "restocked"
                      ? o("saveStockDecision")
                      : o("goodsBack")
                  }
                  money={money}
                  onRecord={(goods) => onRecord(step, goods)}
                />
              ) : (
                <Button
                  tone="primary"
                  disabled={busy || !step.enabled}
                  onClick={() => void onRecord(step)}
                >
                  {o("goodsBack")}
                </Button>
              ))}
          </div>
        );
      })}
      {canEdit && brought?.positions && (
        <Stack gap="3">
          <div>
            <Button
              tone="secondary"
              disabled={busy}
              aria-expanded={open}
              onClick={() => setOpen(!open)}
            >
              {o("goodsBrought")}
            </Button>
          </div>
          {open && (
            <GoodsBack
              offered={brought.positions}
              label={label}
              asksPieces
              refunds={brought.refunds}
              busy={busy || !brought.enabled}
              confirm={o("recordGoodsBack")}
              money={money}
              revision={order.revision}
              quote={(pieces) => onQuote(brought, pieces)}
              onRecord={async (goods) => {
                const done = await onRecord(brought, goods);
                if (done) setOpen(false);
                return done;
              }}
            />
          )}
        </Stack>
      )}
      {canEdit && refund && (
        <Stack gap="2">
          <Field
            label={o("paidBack").replace("{currency}", currency)}
            hint={o("paidBackHint").replace("{amount}", money(most))}
          >
            <TextInput
              inputMode="decimal"
              value={entered}
              disabled={busy}
              onChange={(e) => setTyped(e.target.value)}
            />
          </Field>
          <Button
            tone="secondary"
            disabled={busy || !possible}
            onClick={() => {
              if (!possible) return;
              setTyped(undefined);
              onRefunded(refund, amount);
            }}
          >
            {o("recordRefund")}
          </Button>
        </Stack>
      )}
    </Card>
  );
}
