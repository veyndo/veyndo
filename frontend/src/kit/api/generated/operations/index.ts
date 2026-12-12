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
  Inputs19;
export type OperationName = keyof OperationInputs;
export type OperationCall<N extends OperationName> = {
  name: N;
  arguments: OperationInputs[N];
};
import type { JsonValue } from "./value";
export interface OperationOutputs {
  "merchant.product.content": {
    contentRevision: number;
    id: string;
    revision: number;
    [key: string]: JsonValue | undefined;
  };
  "merchant.product.save": {
    contentRevision: number;
    id: string;
    revision: number;
    [key: string]: JsonValue | undefined;
  };
  "merchant.order": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "merchant.order.note": {
    saved: boolean;
    [key: string]: JsonValue | undefined;
  };
  "checkout.select": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token: string;
    [key: string]: JsonValue | undefined;
  };
  "knowledge.source.detail": {
    id: string;
    kind: string;
    revision: number;
    title: string;
    visibility: string;
    [key: string]: JsonValue | undefined;
  };
  "cart.create": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token: string;
    [key: string]: JsonValue | undefined;
  };
  "cart.replace": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token: string;
    [key: string]: JsonValue | undefined;
  };
  "cart.quote": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token?: string;
    [key: string]: JsonValue | undefined;
  };
  "cart.offer": {
    algorithm: string;
    keyId: string;
    payloadBase64: string;
    signature: string;
    [key: string]: JsonValue | undefined;
  };
  "offer.verify": { valid: boolean; [key: string]: JsonValue | undefined };
  "merchant.run.create": {
    approvalRequired: boolean;
    revision: number;
    state: string;
    taskId: string;
    [key: string]: JsonValue | undefined;
  };
  "merchant.run.status": {
    approvalRequired: boolean;
    revision: number;
    state: string;
    taskId: string;
    [key: string]: JsonValue | undefined;
  };
  "merchant.run.cancel": {
    approvalRequired: boolean;
    revision: number;
    state: string;
    taskId: string;
    [key: string]: JsonValue | undefined;
  };
  "merchant.run.resume": {
    approvalRequired: boolean;
    revision: number;
    state: string;
    taskId: string;
    [key: string]: JsonValue | undefined;
  };
  "merchant.scenario.create": {
    id: string;
    private: boolean;
    synthetic: boolean;
    [key: string]: JsonValue | undefined;
  };
  "merchant.scenario.readiness": {
    currency: string;
    ready: boolean;
    synthetic: boolean;
    [key: string]: JsonValue | undefined;
  };
  "merchant.agents.status": {
    revision: number;
    stopped: boolean;
    [key: string]: JsonValue | undefined;
  };
  "knowledge.autonomy.status": {
    area: string;
    enabled: boolean;
    level: number;
    settingsRevision: number;
    [key: string]: JsonValue | undefined;
  };
  "pos.create": {
    cart: {
      id: string;
      lineItems?: Array<JsonValue>;
      price: {
        currency: string;
        currencyScale: number;
        totalMinor: string;
        [key: string]: JsonValue | undefined;
      };
      revision: number;
      status: string;
      token: string;
      [key: string]: JsonValue | undefined;
    };
    [key: string]: JsonValue | undefined;
  };
  "pos.replace": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token: string;
    [key: string]: JsonValue | undefined;
  };
  "pos.select": {
    id: string;
    lineItems?: Array<JsonValue>;
    price: {
      currency: string;
      currencyScale: number;
      totalMinor: string;
      [key: string]: JsonValue | undefined;
    };
    revision: number;
    status: string;
    token: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.get": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.request": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.offer": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.transition": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.message": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.reject": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.accept": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.quote.release": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.approval.request": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "b2b.approval.decide": {
    id: string;
    revision: number;
    state: string;
    [key: string]: JsonValue | undefined;
  };
  "automation.validate_flow": { revision: number; saved: false; valid: true };
}
