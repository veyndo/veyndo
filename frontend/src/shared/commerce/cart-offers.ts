/** The lines of a cart: which one is meant when it holds a product by itself and as a part of an offer, and which ones change together. */
type Part = { lineId: string; offerId: string; offerVersion: number };
type CartLine = { id: string; quantity: number; offer?: Part };

/** Names one line of a cart. A product stands there once by itself and once for each part of an offer that is sold as it. */
export const lineKey = ({ id, offer }: Omit<CartLine, "quantity">) =>
  offer ? `${id}/${offer.lineId}` : id;

/** A line as a client sends it back with the whole cart; the shop knows the rest of the offer. */
export function sentLine({ id, quantity, offer }: CartLine) {
  if (!offer) return { id, quantity };
  const { lineId, offerId, offerVersion } = offer;
  return { id, quantity, offer: { lineId, offerId, offerVersion } };
}

/** The cart with more of a product by itself. A part of an offer keeps its quantity, because an offer is sold as a whole. */
export function withProduct(
  lines: readonly CartLine[],
  id: string,
  quantity: number,
) {
  const sent = lines.map(sentLine);
  const own = sent.find((line) => line.id === id && !line.offer);
  if (own) own.quantity += quantity;
  else sent.push({ id, quantity });
  return sent;
}

/** The parts of an offer are sold together: a changed quantity moves every cart line of that offer, and none of them stays alone. */
export const withQuantity = <
  Line extends { quantity: number; offer?: { offerId: string } },
>(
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
