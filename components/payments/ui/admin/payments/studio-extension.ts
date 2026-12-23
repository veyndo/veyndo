/** Studio extension of payments: the payments area (payouts, disputes, unclear operations, subscriptions), the agent payments area, the payment ledger panel on the order page and the dashboard card for decisions that wait. */
import { lazy } from "react";
import {
  contribute,
  defineStudioExtension,
} from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "payments",
  routes: [
    {
      id: "payments",
      icon: "card",
      group: "commerce",
      position: 3,
      rights: { any: ["payments.read"] },
      business: {
        commitments: ["grant_access", "meter_usage", "split_settlement"],
        position: 90,
      },
      component: lazy(() => import("./PaymentsRoute")),
    },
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
    contribute({
      id: "payments.unclear",
      kind: "dashboard-card",
      location: "admin.dashboard",
      rights: { any: ["payments.read"] },
      component: lazy(() => import("./UnclearCard")),
    }),
  ],
});
