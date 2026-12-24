/** Studio extension of the business-model workspace and its views on what a business handles: machines, meters, access, contracts and payouts; on the order page it shows what the order still owes. */
import { lazy } from "react";
import {
  contribute,
  defineStudioExtension,
} from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "modularCommerce",
  routes: [
    {
      id: "modularCommerce",
      icon: "layers",
      group: "commerce",
      rights: { any: ["orders.read", "settings.read"] },
      // The views show order records; payouts also need the right to see amounts.
      views: [
        {
          id: "reservations",
          icon: "calendar",
          rights: { any: ["orders.read"] },
          business: {
            commitments: ["loan_and_return", "reserve_window"],
            position: 20,
          },
        },
        {
          id: "metering",
          icon: "gauge",
          rights: { any: ["orders.read"] },
          business: { commitments: ["meter_usage"], position: 30 },
        },
        {
          id: "access",
          icon: "lock",
          rights: { any: ["orders.read"] },
          business: { commitments: ["grant_access"], position: 40 },
        },
        {
          id: "agreements",
          icon: "text",
          rights: { any: ["orders.read"] },
          business: {
            commitments: ["provide_service", "quote_agreement"],
            position: 50,
          },
        },
        {
          id: "settlements",
          icon: "percent",
          rights: { all: ["orders.read"], any: ["payments.read"] },
          business: { commitments: ["split_settlement"], position: 60 },
        },
        {
          id: "staff",
          icon: "check",
          rights: { any: ["orders.read"] },
          business: {
            commitments: [
              "loan_and_return",
              "reserve_window",
              "grant_access",
              "provide_service",
            ],
            position: 65,
          },
        },
      ],
      component: lazy(() => import("./ModularCommerceRoute")),
    },
  ],
  contributions: [
    contribute({
      id: "modularCommerce.owed",
      kind: "page-slot",
      location: "admin.order",
      rights: { any: ["orders.read"] },
      component: lazy(() => import("./OrderObligationsPanel")),
    }),
  ],
});
