/** What came or comes back of an order: every accepted withdrawal with its pieces and money, the arrival of the goods, and money the shop paid back without a provider. */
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
import type { OrderAction } from "./OrderWorkflow";

type Pieces = { id: string; quantity: number };
type OrderReturn = {
  id: string;
  state: string;
  whole: boolean;
  positions: Pieces[];
  creditMinor: number;
  refundMinor: number;
};

export default function OrderReturns({
  order,
  busy,
  canEdit,
  onReceived,
  onRefunded,
}: {
  order: any;
  busy: boolean;
  canEdit: boolean;
  onReceived: (action: OrderAction) => void;
  onRefunded: (action: OrderAction, amountMinor: number) => void;
}) {
  const { o, locale } = useOperationsText();
  const currency: string = order.cart.price.currency ?? "EUR";
  const digits = minorUnitDigits(currency);
  const actions: OrderAction[] = order.workflow?.actions ?? [];
  const refund = actions.find((a) => a.amountMinor !== undefined);
  const most = refund?.amountMinor ?? 0;
  const [typed, setTyped] = useState<string>();
  const returns: OrderReturn[] = order.returns ?? [];
  if (!returns.length && !refund) return null;
  const money = (minor: number) => formatMinorUnits(minor, currency, locale);
  const label = (id: string) =>
    order.lineItems?.find(
      (item: any) => item.referencedId === id || item.id === id,
    )?.label ?? id;
  const entered = typed ?? (most / 10 ** digits).toFixed(digits);
  const amount = minorAmount(entered, digits);
  const possible = amount !== undefined && amount > 0 && amount <= most;
  return (
    <Card level={2} title={o("returnsTitle")}>
      {returns.map((entry) => {
        const arrival = actions.find((a) => a.returnId === entry.id);
        return (
          <div className="orders-package" key={entry.id}>
            <div className="section-heading">
              <strong>{o("return")}</strong>
              <Badge>{o(entry.state)}</Badge>
            </div>
            {entry.whole && <p>{o("wholeWithdrawal")}</p>}
            <ul className="shipment-positions">
              {entry.positions.map((position) => (
                <li key={position.id}>
                  <span>{label(position.id)}</span>
                  <strong>{`×\u00a0${position.quantity}`}</strong>
                </li>
              ))}
            </ul>
            {entry.refundMinor > 0 && (
              <p>
                {o("returnRefund")}: <strong>{money(entry.refundMinor)}</strong>
              </p>
            )}
            {entry.creditMinor > 0 && (
              <p>
                {o("returnCredit")}: <strong>{money(entry.creditMinor)}</strong>
              </p>
            )}
            {canEdit && arrival && (
              <>
                <small>{o("goodsBackHint")}</small>
                <Button
                  tone="primary"
                  disabled={busy || !arrival.enabled}
                  onClick={() => onReceived(arrival)}
                >
                  {o("goodsBack")}
                </Button>
              </>
            )}
          </div>
        );
      })}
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
