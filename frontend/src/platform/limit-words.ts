/** The words of the limits and cache scopes the server knows, shared by the controls of a shop and the protocol. */
import type { PlatformOperationsWord } from "../shared/i18n/platform-operations-i18n";
import type { Rule, Surface } from "./operations-api";

export const limitSurfaces: [Surface, PlatformOperationsWord][] = [
  ["store", "surfaceStore"],
  ["admin", "surfaceAdmin"],
  ["mcp", "surfaceMcp"],
];
export const limitFields: [keyof Rule, PlatformOperationsWord][] = [
  ["rate", "rate"],
  ["burst", "burst"],
  ["clientRate", "clientRate"],
  ["clientBurst", "clientBurst"],
];
export const purgeScopes: [string, PlatformOperationsWord][] = [
  ["shop", "purgeShop"],
  ["channel", "purgeChannel"],
  ["lists", "purgeLists"],
  ["details", "purgeDetails"],
  ["navigation", "purgeNavigation"],
  ["apps", "purgeApps"],
  ["product", "purgeProduct"],
];
