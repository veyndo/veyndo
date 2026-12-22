/** Studio extension of the business-model workspace and its views on what a business handles: machines, meters, access, contracts and payouts. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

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
      ],
      component: lazy(() => import("./ModularCommerceRoute")),
    },
  ],
});
