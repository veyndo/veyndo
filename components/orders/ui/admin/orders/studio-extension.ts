/** Studio extension of order operations. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "orders",
  routes: [
    {
      id: "orders",
      icon: "box",
      group: "commerce",
      rights: { all: ["customers.pii"], any: ["orders.read"] },
      business: {
        commitments: [
          "deliver",
          "loan_and_return",
          "reserve_window",
          "provide_service",
          "split_settlement",
          "quote_agreement",
        ],
        position: 70,
      },
      component: lazy(() => import("./OrdersRoute")),
    },
  ],
});
