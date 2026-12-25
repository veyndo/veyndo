/** When the goods of a cart or an order arrive, delivery by delivery, and whether anything of it travels at all. The server decides both; every page of the shop reads them here. */
import type { Arrival } from "../../kit/storefront";

export type DeliveryDate = Pick<Arrival, "earliest" | "latest" | "startsAt"> & {
  /** Counted from the day of the order, or the start of a booked time. */
  basis?: "calendar-days" | "booked-start";
};
type Delivery = {
  deliveryDate?: DeliveryDate;
  shippingMethod?: { id: string };
};
type Shipped = { requiresShipping?: boolean; deliveries?: Delivery[] };

export const isPickup = ({ shippingMethod }: Delivery) =>
  shippingMethod?.id === "pickup";

/** Every delivery with its day; none when nothing travels. */
export const arrivals = (deliveries: Delivery[] = []): Arrival[] =>
  deliveries.flatMap((delivery) =>
    delivery.deliveryDate
      ? [{ ...delivery.deliveryDate, pickup: isPickup(delivery) }]
      : [],
  );

/** Whether the buyer waits for goods. A cart of an earlier release does not say it; one that lists no delivery has none. */
export const somethingTravels = ({ requiresShipping, deliveries }: Shipped) =>
  requiresShipping ?? deliveries?.length !== 0;

/** Whether a parcel goes to an address; what the buyer collects needs none. */
export const goesToAnAddress = (order: Shipped) =>
  somethingTravels(order) &&
  !(order.deliveries?.length && order.deliveries.every(isPickup));

/** What shipping costs: always what was charged, and nothing to state where nothing is shipped or charged. An earlier release
 * charged a method for a booked time too, and an app can add to the shipping of downloads. */
export const shippingCost = (
  cart: Shipped & { shippingCosts: { totalPrice: number } },
) => {
  const charged = cart.shippingCosts.totalPrice;
  return charged || somethingTravels(cart) ? charged : undefined;
};
