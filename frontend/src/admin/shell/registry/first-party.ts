/** The project selects the extensions. Preserve the existing first accessible route for every role. */
import { createStudioRegistry } from "./registry";
import type { Tab } from "../navigation";
import installed from "./installed";

const order = [
  "setup",
  "design",
  "assistant",
  "dashboard",
  "intelligence",
  "agents",
  "catalog",
  "imports",
  "orders",
  "payments",
  "modularCommerce",
  "customers",
  "b2b",
  "pos",
  "channels",
  "automation",
  "apps",
  "developer",
  "environments",
  "health",
  "team",
  "mandates",
  "settings",
  "reports",
  "extensibility",
  "views",
];
function rank(id: string) {
  const index = order.indexOf(id);
  return index < 0 ? order.length : index;
}
export const studioRegistry = createStudioRegistry<Tab>(
  [...installed].sort((a, b) => rank(a.id) - rank(b.id)),
);
