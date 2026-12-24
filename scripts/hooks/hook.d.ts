/** The host a commerce hook sees. There is nothing else: no network, no clock, no files, no other globals. */

/** Money amounts are whole minor units of the cart currency, for example cents. `scale` is the number of decimals. */
interface Money { readonly minor: number; readonly currency: string; readonly scale: number }
interface CartItem { readonly id: string; readonly quantity: number; readonly price: Money }
interface Cart { readonly items: readonly CartItem[]; readonly subtotal: Money }
interface Product { readonly id: string; readonly stock: number; readonly price: Money }
/** One declared record of the app. A field that does not exist, or has another kind, stops the hook. */
interface AppRecord {
  has(field: string): boolean;
  text(field: string): string;
  /** A whole number. */
  whole(field: string): number;
  flag(field: string): boolean;
}
type HookKind = "price" | "discount" | "shipping" | "validation";
interface HookInput {
  /** "gross" or "net". */
  readonly taxStatus: string;
  readonly salesChannel: string;
  /** Empty when the buyer has no customer group. */
  readonly customerGroup: string;
  /** Current delivery cost in minor units; 0 when there is none yet. */
  readonly shippingCosts: number;
}
interface HookOutcome {
  /** Whole minor units. "price" adds it to the goods, "discount" takes it off, "shipping" adds it to the delivery cost and may be negative, "validation" must be 0. */
  readonly adjustment: number;
  /** false stops the checkout with the reason. */
  readonly accepted: boolean;
  /** Letters, digits and underscores, at most 100. */
  readonly reasonCode: string;
}
declare function cart(): Cart;
declare function product(id: string): Product | null;
declare function record(entity: string, id: string): AppRecord | null;

declare const Math: {
  floor(value: number): number;
  ceil(value: number): number;
  round(value: number): number;
  trunc(value: number): number;
  abs(value: number): number;
  min(first: number, ...others: number[]): number;
  max(first: number, ...others: number[]): number;
};
interface String {
  startsWith(part: string): boolean;
  endsWith(part: string): boolean;
  includes(part: string): boolean;
}
interface ReadonlyArray<T> {
  readonly length: number;
  readonly [index: number]: T;
  includes(value: T): boolean;
  some(test: (value: T, index: number) => boolean): boolean;
  every(test: (value: T, index: number) => boolean): boolean;
  find(test: (value: T, index: number) => boolean): T | undefined;
  filter(test: (value: T, index: number) => boolean): T[];
  map<R>(change: (value: T, index: number) => R): R[];
  forEach(visit: (value: T, index: number) => void): void;
  reduce<R>(step: (sum: R, value: T, index: number) => R, start: R): R;
}
interface Array<T> extends ReadonlyArray<T> {}
interface Boolean {}
interface Number {}
interface Object {}
interface Function {}
interface CallableFunction extends Function {}
interface NewableFunction extends Function {}
interface IArguments {}
interface RegExp {}
