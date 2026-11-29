/** Studio extension of payments: the payment ledger panel on the order page and the agent payments area. */
import { lazy } from "react";
import {
  contribute,
  defineStudioExtension,
} from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "payments",
  routes: [
    {
      id: "agentPayments",
      icon: "card",
      group: "commerce",
      requires: "data",
      rights: { any: ["payments.read"] },
      component: lazy(() => import("./AgentPaymentsRoute")),
    },
  ],
  contributions: [
    contribute({
      id: "payments.order",
      kind: "page-slot",
      location: "admin.order.payment",
      rights: { any: ["payments.read", "payments.manage"] },
      component: lazy(() => import("./OrderPayment")),
    }),
  ],
});
