/** Public interface of kit/storefront: part contracts and the parts they define. */
import "../tokens";
import "./storefront.css";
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
export { CommerceFlow } from "./CommerceFlow";
export type { StorefrontTaskBundle } from "./CommerceFlow";
export { definePart } from "./contract";
export type { AnyPart, Part, PartDefinition, PartEvents } from "./contract";
export {
  storefrontText,
  commitmentText,
  chargeText,
  stepText,
  actionText,
  recordKindText,
  money,
  momentText,
  arrivalText,
  dateText,
  dueDayText,
  windowText,
  freeText,
  periodText,
  chargePeriod,
  everyPeriodText,
  perPeriodText,
  day,
} from "./storefront-i18n";
export type { Arrival } from "./storefront-i18n";
export {
  registerPartElements,
  addToCartEvent,
  checkoutEvent,
  quantityEvent,
  openEvent,
  selectEvent,
} from "./elements";
export { PartForm } from "./PartForm";
export { start as startMcpView, channel as mcpChannel } from "./mcp-app";
export type { RenderMeta } from "./mcp-app";
export type { PartFormProps } from "./PartForm";
export {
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
};
export type { RecordListKind, RecordListRow } from "./RecordList";
export { parts, partById } from "./parts";
export type { PartId } from "./parts";
