/** Statements, operators and own functions of the hook language; the suite compares the component with plain JavaScript. */
interface Total {
  units: number;
  value: number;
}
const GROUPS = ["wholesale", "vip", "größe"] as const;
const half = (value: number): number => Math.round(value / 2);

function digits(value: number): number {
  return value < 10 ? 1 : 1 + digits(Math.floor(value / 10));
}
function totals(items: readonly CartItem[]): Total {
  let units = 0;
  let value = 0;
  for (const { quantity, price: { minor } } of items) {
    units += quantity;
    value += quantity * minor;
  }
  return { value, units };
}
function byKind(kind: HookKind): number {
  switch (kind) {
    case "price":
      return 1;
    case "discount":
    case "shipping": {
      const extra = kind === "shipping" ? 10 : 20;
      return extra + 1;
    }
    default:
      return 0;
  }
}
function scan(items: readonly CartItem[]): number {
  let seen = 0;
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item.id.startsWith("skip-")) continue;
    if (item.id.endsWith("-stop")) break;
    if (item.id.includes("gift") || !item.quantity) {
      seen += 100;
    } else if (item.price.minor % 7 === 0 && item.quantity >= 2) {
      seen -= item.price.minor % 5;
    }
    seen++;
  }
  let rounds = seen;
  while (rounds > 9) {
    rounds = Math.trunc(rounds / 3);
    if (rounds === 4) break;
  }
  return seen * 10 + rounds;
}
export function evaluate(kind: HookKind, input: HookInput): HookOutcome {
  const { items, subtotal } = cart();
  const sum = totals(items);
  let result = byKind(kind) * 100000;
  result += scan(items);
  result += half(sum.value) + digits(sum.value) + Math.min(sum.units, 12, 30) - Math.ceil(sum.value / 7) + Math.abs(-sum.units);
  const known = GROUPS.includes(input.customerGroup as (typeof GROUPS)[number]);
  if (known) result += 11;
  if (input.taxStatus !== "gross" || input.salesChannel === "b2b") result += 13;
  result += input.shippingCosts;
  let reasonCode = "plain";
  if (subtotal.minor === sum.value) reasonCode = known ? "known_and_equal" : "equal";
  else if (sum.units > 0) reasonCode = "other";
  if (kind === "validation") return { adjustment: 0, accepted: result % 2 === 0, reasonCode };
  return { reasonCode, accepted: result > 0, adjustment: Math.max(-1000000, Math.min(result, 1000000)) };
}
