/** Studio extension of customer management: the customer directory and the personal agents shoppers link to their accounts. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "customers",
  routes: [
    {
      id: "customers",
      icon: "people",
      group: "commerce",
      rights: { all: ["customers.pii"], any: ["customers.read"] },
      component: lazy(() => import("./CustomersRoute")),
    },
    {
      id: "personalAgents",
      icon: "people",
      group: "commerce",
      requires: "data",
      rights: { any: ["customers.read"] },
      component: lazy(() => import("./PersonalAgentsRoute")),
    },
  ],
});
