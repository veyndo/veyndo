/** The parts of an offer are sold together: a changed quantity moves every cart line of that offer, and none of them stays alone. */
type CartLine = { quantity: number; offer?: { offerId: string } };

export const withQuantity = <Line extends CartLine>(
  lines: readonly Line[],
  changed: Line,
  quantity: number,
): Line[] =>
  lines
    .map((line) =>
      line === changed ||
      (changed.offer && line.offer?.offerId === changed.offer.offerId)
        ? { ...line, quantity }
        : line,
    )
    .filter((line) => line.quantity > 0);
