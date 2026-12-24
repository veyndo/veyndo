/** Generated native operation input contracts; do not edit. */
/** The registry determines operation names, requests and declared results. */
import type { Inputs0 } from "./inputs-0";
import type { Inputs1 } from "./inputs-1";
import type { Inputs2 } from "./inputs-2";
import type { Inputs3 } from "./inputs-3";
import type { Inputs4 } from "./inputs-4";
import type { Inputs5 } from "./inputs-5";
import type { Inputs6 } from "./inputs-6";
import type { Inputs7 } from "./inputs-7";
import type { Inputs8 } from "./inputs-8";
import type { Inputs9 } from "./inputs-9";
import type { Inputs10 } from "./inputs-10";
import type { Inputs11 } from "./inputs-11";
import type { Inputs12 } from "./inputs-12";
import type { Inputs13 } from "./inputs-13";
import type { Inputs14 } from "./inputs-14";
import type { Inputs15 } from "./inputs-15";
import type { Inputs16 } from "./inputs-16";
import type { Inputs17 } from "./inputs-17";
import type { Inputs18 } from "./inputs-18";
import type { Inputs19 } from "./inputs-19";
import type { Inputs20 } from "./inputs-20";
import type { Inputs21 } from "./inputs-21";
import type { Inputs22 } from "./inputs-22";
import type { Inputs23 } from "./inputs-23";
import type { Inputs24 } from "./inputs-24";
export type OperationInputs = Inputs0 &
  Inputs1 &
  Inputs2 &
  Inputs3 &
  Inputs4 &
  Inputs5 &
  Inputs6 &
  Inputs7 &
  Inputs8 &
  Inputs9 &
  Inputs10 &
  Inputs11 &
  Inputs12 &
  Inputs13 &
  Inputs14 &
  Inputs15 &
  Inputs16 &
  Inputs17 &
  Inputs18 &
  Inputs19 &
  Inputs20 &
  Inputs21 &
  Inputs22 &
  Inputs23 &
  Inputs24;
export type OperationName = keyof OperationInputs;
export type OperationCall<N extends OperationName> = {
  name: N;
  arguments: OperationInputs[N];
};
import type { JsonValue } from "./value";
export interface OperationOutputs {
  "currency.list": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "currency.select": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.currencies.refresh": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.currencies.generate": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.currencies.jobs": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.currencies.job": {
    base?: string;
    currencies?: JsonValue;
    jobId?: string;
    jobs?: Array<JsonValue>;
    selected?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "privacy.policy": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "privacy.consent": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "legal.accept": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "legal.request": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "merchant.legal.requests": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "merchant.legal.review": {
    accepted?: boolean;
    id?: string;
    requests?: Array<JsonValue>;
    status?: string;
    version?: string;
  } & Record<string, JsonValue>;
  "merchant.history": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.history.version": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.history.restore": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.customer.groups": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.media.list": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.commerce.dependencies": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.media.provider": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.media.create": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.media.detail": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.media.apply": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.company": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.company.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.commerce.read": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.commerce.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.translations.list": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.translations.create": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.translations.detail": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.translations.control": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.translations.apply": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.products": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.product.create": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.categories": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.category.create": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.category.save": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "automation.catalog": {
    actionFacts?: Array<JsonValue>;
    actions: Array<string>;
    apps?: Array<JsonValue>;
    completeUpstreamConditionCatalog?: boolean;
    conditions: Array<string>;
    events: Array<string>;
    fieldKinds?: JsonValue;
    fields?: Array<string>;
    flowCatalogVersion?: number;
    inputKinds?: Array<string>;
    pipelineContract?: JsonValue;
    rules?: Array<JsonValue>;
    sourceActions: Array<JsonValue>;
    sourceConditions: Array<JsonValue>;
    upstream?: string;
  } & Record<string, JsonValue>;
  "automation.list": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.save": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.dependencies": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.delete": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.preview": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.import": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "merchant.workflow": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.workflow.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.product.content": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.product.save": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.product.assets": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "merchant.asset.publish": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.customer.addresses": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customer.address.save": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customer.address.delete": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customers": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customer": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customer.save": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.order": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.order.transition": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.order.note": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.delivery.split": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.receipts": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.receipt.create": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.custom.types": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.custom.type.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.custom.values": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.custom.values.set": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.custom.search": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "developer.archive": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "developer.builds": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "developer.import": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "developer.stage": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "developer.task": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "catalog.search": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "catalog.detail": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "checkout.options": {
    countries?: Array<string>;
    currencies?: Array<JsonValue>;
    paymentMethods?: Array<JsonValue>;
    shippingMethods?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "checkout.select": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "knowledge.graph": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.search": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.external": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.product": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.workspace": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.preview": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.domain.search": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.source.detail": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.source.create": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.source.edit": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.source.visibility": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.source.archive": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "cart.create": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.replace": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.quote": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.offer": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "offer.verify": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "checkout.complete": {
    approvalId?: string;
    approvalRequired?: boolean;
    cart?: JsonValue;
    id?: string;
    obligations?: Array<JsonValue>;
    orderNumber?: string;
    payment?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.plan": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.apply": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.orders": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.media.caption": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.create": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.status": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.explain": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.pause": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.cancel": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.resume": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.run.develop": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.create": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.business": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.stop": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.status": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.list": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.readiness": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.stock": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.attacks": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.probe": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.year": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.year.plan": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.year.evidence": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.year.compare": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.scenario.clock.set": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.apps.search": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.apps.read": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.agents.status": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.agents.control": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    runId?: string;
    runs?: Array<JsonValue>;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.grid.plan": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.customer.lookup": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "team.roles": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "team.role.save": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "team.role.dependencies": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "team.role.delete": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "knowledge.behavior": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.behavior.journey": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.goals": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.goal.create": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.goal.close": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiments": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.create": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.start": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.stop": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.finish": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.suggest": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.publish": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.experiment.report": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "catalog.facts": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "knowledge.autonomy.apply": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.autonomy.revert": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.autonomy.status": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.claims": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.claim.propose": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.claim.review": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.extract": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "knowledge.compile": {
    claims?: Array<JsonValue>;
    documents?: Array<JsonValue>;
    experiments?: Array<JsonValue>;
    goals?: Array<JsonValue>;
    id?: string;
    items?: Array<JsonValue>;
    status?: string;
  } & Record<string, JsonValue>;
  "checkout.payment.methods": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "checkout.payment.method.revoke": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "checkout.payment.instructions": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.payment.instructions": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.payment": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.payment.details": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.payment.providers": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.payment.onboarding": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    methods?: Array<JsonValue>;
    nextCursor?: string | null;
    providers?: Array<JsonValue>;
    settlement?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "catalog.lookup": {
    categories?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    items?: Array<JsonValue>;
    nextCursor?: string | null;
    products?: Array<JsonValue>;
    revision?: number;
  } & Record<string, JsonValue>;
  "checkout.continue": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "account.orders": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "account.reorder": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "account.profile": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.app.history": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.app.restore": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.task": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.propose": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.plan": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.apply": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.edit": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.site.commands": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.reports.read": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.work.read": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.read": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.save": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.views": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.view.sources": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.view.read": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.view.preview": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.view.save": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "studio.workspace.view.delete": {
    document?: JsonValue;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.package.preview": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.package.export": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.package.review": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.package.import": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.release.list": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.release.review_take_back": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.import.inspect": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.import.record": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.customer.creation": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.customer.create": {
    addresses?: Array<JsonValue> | JsonValue;
    customers?: Array<JsonValue>;
    elements?: Array<JsonValue>;
    email?: string;
    hasMore?: boolean;
    id?: string | null;
    nextCursor?: string | null;
    roles?: Array<JsonValue>;
  } & Record<string, JsonValue>;
  "merchant.order.context": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.order.review": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.order.complete": {
    elements?: Array<JsonValue>;
    hasMore?: boolean;
    id?: string;
    nextCursor?: string | null;
    orderNumber?: string;
    orders?: Array<JsonValue>;
    receipts?: Array<JsonValue>;
    revision?: number;
    state?: string;
  } & Record<string, JsonValue>;
  "merchant.catalog.context": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.catalog.prepare": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.catalog.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "pos.customers": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.customer": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.discount": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.receipt": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.channels": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.payment": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.reconcile": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.catalog": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.context": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.detail": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.currency": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.coupons": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.create": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.cart": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.replace": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.select": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.accept": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.complete": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.held": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "pos.sales": {
    id?: string;
    items?: Array<JsonValue>;
    registerId?: string;
    sessionId?: string;
    status?: string;
    totalMinor?: number;
  } & Record<string, JsonValue>;
  "b2b.company.create": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.settings.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.configuration": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.requisition.import": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.unit.orders": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.catalog.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quotes": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.get": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.current": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quotes.merchant": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.request": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.offer": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.transition": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.message": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.reject": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.accept": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quote.release": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.lists": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.list.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.list.delete": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.list.apply": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.quick-order": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.companies": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.company": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.company.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.unit.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.member.save": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.contexts": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.select": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.approval.request": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.approvals": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "b2b.approval.decide": {
    companyId?: string;
    id?: string;
    items?: Array<JsonValue>;
    revision?: number;
    status?: string;
    unitId?: string;
  } & Record<string, JsonValue>;
  "automation.compare_history": {
    data?: JsonValue;
    flows?: Array<JsonValue>;
    id?: string;
    inputs?: Array<JsonValue>;
    items?: Array<JsonValue>;
    revision?: number;
    rules?: Array<JsonValue>;
    valid?: boolean;
  } & Record<string, JsonValue>;
  "automation.validate_flow": { revision: number; saved: false; valid: true };
  "commerce.models.compile": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.offers.list": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.offers.revise": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.offers.withdraw": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.authority.check": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.authority.take_over": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.authority.switch": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.agreements.bind": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.agreements.settle": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.parts.end": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.capacity.pool.save": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.capacity.reserve": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.capacity.release": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.entitlements.grant": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.entitlements.transition": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.rentals.create": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.rentals.transition": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.metering.record": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.metering.rate": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.splits.record": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.splits.release": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.splits.recover": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.splits.refund": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.usage.payment.record": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.records.list": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.reconcile": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.tasks.plan": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.tools.discover": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.inspect_project_lock": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.discover_offers": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.inspect_action_space": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.read_ledger_statement": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.reserve_allocation": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.request_quote": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.commit_agreement": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.propose_amendment": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.accept_amendment": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.submit_attestation": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.record_meter_reading": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.close_billing_period": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.approve_mandate_action": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "commerce.eis.reconcile_effect": {
    id?: string;
    items?: Array<JsonValue>;
    ok?: boolean;
    revision?: number;
    status?: string;
  } & Record<string, JsonValue>;
  "merchant.project.resolve": {
    currentAdmission: { admitted: Array<string>; denied: Array<string> };
    installationPerformed: false;
    resolution: {
      added: {
        approvalRequired: Array<string>;
        eventContracts: Array<string>;
        migrationFiles: Array<string>;
        modules: Array<string>;
        operations: Array<string>;
        packageMigrations: Array<string>;
        packagePermissions: Array<string>;
        permissionRequirements: Array<string>;
        routes: Array<string>;
        studio: Array<string>;
        surfaces: Array<string>;
        tables: Array<string>;
      };
      changedProviders: Array<string>;
      lock: {
        format: 1;
        order: Array<string>;
        providers: Record<
          string,
          {
            bound: Record<
              string,
              "required" | "optional" | "host" | "projection"
            >;
            capability: string;
            contractHash: string;
            package?: {
              contractDigest: string | null;
              digest: string;
              permissions: Array<string>;
              ports: Record<
                string,
                {
                  action: string;
                  provider: string;
                  schemaHash: string;
                  version: string;
                }
              >;
            };
            sourceHash: string;
            version: string;
          }
        >;
        roots: Array<string>;
        selected: {
          approvalRequired: Array<string>;
          eventContracts: Array<string>;
          migrationFiles: Array<string>;
          modules: Array<string>;
          operations: Array<string>;
          packageMigrations: Array<string>;
          packagePermissions: Array<string>;
          permissionRequirements: Array<string>;
          routes: Array<string>;
          studio: Array<string>;
          surfaces: Array<string>;
          tables: Array<string>;
        };
        source:
          "compiled-native-catalog" | "compiled-native-and-active-packages";
      };
      lockSha256: string;
      missingOutputSchemas: Array<string>;
      missingPrerequisites: Record<string, Array<string>>;
      mode: "workspace-preview-only";
      removed: {
        approvalRequired: Array<string>;
        eventContracts: Array<string>;
        migrationFiles: Array<string>;
        modules: Array<string>;
        operations: Array<string>;
        packageMigrations: Array<string>;
        packagePermissions: Array<string>;
        permissionRequirements: Array<string>;
        routes: Array<string>;
        studio: Array<string>;
        surfaces: Array<string>;
        tables: Array<string>;
      };
    };
    runtimeReadiness: {
      activePackages: Array<string>;
      externalChecksRequired: Array<string>;
      providerHealth: "notProbed";
      registeredNative: Array<string>;
    };
  };
  "merchant.operations.list": {
    flowActions: Array<
      {
        admitted: boolean;
        cost: string;
        facts: {
          audience: "shopper" | "merchant";
          conditions: Array<string>;
          effects: Array<string>;
          permissions: Array<string>;
          requires: Array<string>;
          risk: "low" | "medium" | "high";
          writes: boolean;
        } & Record<string, JsonValue>;
        name: string;
        requiresApproval: boolean;
      } & Record<string, JsonValue>
    >;
    operations: Array<
      {
        admitted: boolean;
        cost: string;
        facts: {
          audience: "shopper" | "merchant";
          conditions: Array<string>;
          effects: Array<string>;
          permissions: Array<string>;
          requires: Array<string>;
          risk: "low" | "medium" | "high";
          writes: boolean;
        } & Record<string, JsonValue>;
        name: string;
        readOnly: boolean;
        requiresApproval: boolean;
        ucp: Array<string>;
      } & Record<string, JsonValue>
    >;
    ucpCapabilities: Array<
      {
        id: string;
        operations: Array<string>;
        requiresApproval: boolean;
        version: string;
      } & Record<string, JsonValue>
    >;
    version: 1;
  };
  "merchant.operations.check": {
    approvalRequired: boolean;
    executable: boolean;
    steps: Array<{
      argumentError?: string;
      compensation?: string;
      index: number;
      name: string;
      reasons: Array<string>;
      unmetRequires: Array<string>;
      verdict: "allowed" | "approval" | "blocked" | "unknown";
    }>;
  };
  "merchant.operations.index": {
    admitted: Array<string>;
    digest: string;
    duplicates: Array<{
      participants: Array<{ active: boolean; id: string; module: string }>;
      reason:
        | "providedPort"
        | "storefrontPlacement"
        | "commerceHook"
        | "paymentMethod"
        | "apiRoute"
        | "callContract"
        | "nativeOperation";
      subject: string;
    }>;
    modules: Array<{
      availability: "native" | "active" | "inactive" | "installable";
      bindings: Record<string, "required" | "optional" | "projection" | "host">;
      contractHash: string;
      events: Array<string>;
      id: string;
      kind: "native" | "local" | "app";
      license?: string;
      name: string;
      operations: Array<{
        available: boolean;
        hasOutput: boolean;
        name: string;
        permissions: Array<string>;
        requires: Array<string>;
        requiresApproval: boolean;
        schemaHash: string;
      }>;
      origin?: {
        digest: string;
        name: string;
        publisher: string;
        verified: boolean;
        version: string;
      };
      ports: Array<string>;
      purpose?: Record<string, string>;
      routes: Array<string>;
      sourceHash: string;
      studio: Array<string>;
      surfaces: Array<string>;
      tables: Array<string>;
      title: Record<string, string>;
      unresolved?: string;
      version: string;
    }>;
    nextOffset?: number;
    services: Array<{
      digestPinned: boolean;
      health: "notProbed";
      id: string;
      module: string;
      state: "configured" | "unapproved" | "missing";
    }>;
    shared: Array<{
      availability: "shared";
      description: Record<string, string>;
      digest: string;
      id: string;
      kind: "app" | "flow" | "model";
      languages?: Array<string>;
      license: string;
      name: string;
      publisher: string;
      title: Record<string, string>;
      version: string;
    }>;
    totalModules: number;
    version: 3;
  };
}
