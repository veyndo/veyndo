/** The first program of a new rule: it lets every cart pass unchanged and shows the shape the compiler expects. */
export const STARTER = `export function evaluate(kind: HookKind, input: HookInput): HookOutcome {
  const { items, subtotal } = cart();
  if (kind !== "discount" || items.length === 0 || subtotal.currency !== "EUR") {
    return { adjustment: 0, accepted: true, reasonCode: "not_applied" };
  }
  return { adjustment: 0, accepted: true, reasonCode: "not_applied" };
}
`;
