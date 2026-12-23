/** The list of storefront parts in builder order and lookup by id. */
import { productCard } from "./ProductCard";
import { productSummary } from "./ProductSummary";
import { cartSummary } from "./CartSummary";
import { checkoutSteps } from "./CheckoutSteps";
import { accountOverview, orderList } from "./AccountOverview";
import { offerBundle } from "./OfferBundle";
import { capacitySlot } from "./CapacitySlot";
import { entitlementList } from "./EntitlementList";
import { usageMeter } from "./UsageMeter";
import { recordList } from "./RecordList";
import type { AnyPart } from "./contract";
/** Every storefront part, in builder order. */
export const parts = [
  productCard,
  productSummary,
  cartSummary,
  checkoutSteps,
  accountOverview,
  orderList,
  offerBundle,
  capacitySlot,
  entitlementList,
  usageMeter,
  recordList,
] as const;
export type PartId = (typeof parts)[number]["id"];
/** The part with `id`, if it exists. */
export const partById = (id: string): AnyPart | undefined =>
  (parts as readonly AnyPart[]).find((part) => part.id === id);
