/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs9 {
  "merchant.scenario.list": JsonValue;
  "merchant.scenario.readiness": JsonValue;
  "merchant.scenario.stock": { approve: boolean; quantity: number };
  "merchant.scenario.attacks": JsonValue;
  "merchant.scenario.probe": JsonValue;
  "merchant.scenario.year": {
    assumptions: Array<{
      high: number;
      low: number;
      name:
        | "customers"
        | "bookingsPerCustomer"
        | "leadDays"
        | "bookedDays"
        | "usagePerDay"
        | "leavers"
        | "latePayers"
        | "paymentDelay"
        | "lateReturns"
        | "returnDelay"
        | "damagedReturns";
      source: { kind: "example" | "stated" | "measured"; note?: string };
      unit: "people" | "bookings" | "days" | "unitsPerDay" | "percent";
      value: number;
    }>;
    days: number;
    offer: string;
    requestId: string;
    seed: number;
    shares?: Array<{
      high: number;
      low: number;
      part: string;
      source: { kind: "example" | "stated" | "measured"; note?: string };
      value: number;
    }>;
    startDate: string;
    title: string;
  };
  "merchant.scenario.year.plan": JsonValue;
  "merchant.scenario.year.evidence": {
    after?: number;
    figure?: string;
    id: string;
    part?: string;
  };
  "merchant.scenario.year.compare": {
    id: string;
    otherId: string;
    otherShop: string;
  };
  "merchant.scenario.clock.set": { at: number };
  "merchant.apps.search": { after?: string; limit?: number; query?: string };
  "merchant.apps.read": { action: string; app: string; arguments: JsonValue };
}
