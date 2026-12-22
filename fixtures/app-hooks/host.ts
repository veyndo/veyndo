/** Lists, products and records of the hook language; the suite compares the component with plain JavaScript. */
type Tier = { from: number; bps: number; label: string };
const TIERS: Tier[] = [
  { from: 3, bps: 250, label: "three" },
  { from: 10, bps: 750, label: "ten" },
  { bps: 1000, label: "twenty", from: 20 },
];
const LIMIT = 40 * 100;
const units = (items: readonly CartItem[]) => items.reduce((sum, item) => sum + item.quantity, 0);

function lists(items: readonly CartItem[]): number {
  const large = items.filter((item) => item.quantity * item.price.minor > LIMIT);
  const values = items.map((item, index) => item.price.minor + index);
  const first = items.find((item) => item.quantity > 4);
  let visits = 0;
  items.forEach((item) => {
    if (item.quantity === 1) return;
    visits += item.quantity;
  });
  const most = values.reduce((best, next) => Math.max(best, next), 0);
  const tier = TIERS.filter((candidate) => units(items) >= candidate.from).reduce<Tier | null>((_, candidate) => candidate, null);
  const flags = (items.some((item) => item.id === "a") ? 1 : 0) + (items.every((item) => item.price.scale === 2) ? 2 : 0);
  return large.length + most + (first ? first.quantity : 0) + visits + flags + (tier?.bps ?? 0) + (values.includes(500) ? 7 : 0);
}
function stock(id: string): number {
  const known = product(id);
  if (known === null) return -1;
  if (!known.stock) return 0;
  return known.stock > 5 && known.price.currency === "EUR" ? known.stock : 5;
}
function rules(): number {
  const rule = record("rules", "main");
  if (!rule) return 0;
  const bonus = rule.has("bonus") ? rule.whole("bonus") : 3;
  return rule.flag("active") && rule.text("note") === 'say "hi"\\\n' ? bonus : -bonus;
}
export function evaluate(kind: HookKind): HookOutcome {
  const { items } = cart();
  const twice = (value: number) => value * 2;
  const label = TIERS.find((tier) => tier.from <= units(items))?.label ?? "none";
  const result = lists(items) + stock("a") * 3 + stock("missing") + rules() + twice(twice(items.length));
  return { adjustment: kind === "validation" ? 0 : result, accepted: true, reasonCode: label };
}
