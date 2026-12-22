/** Studio extension of the saved views: lists a member described once and opens again from their own navigation. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "views",
  routes: [
    {
      id: "savedViews",
      icon: "eye",
      // Whoever may read one of the lists can keep a view of it; the server decides per list and column.
      rights: { any: ["orders.read", "customers.read", "catalog.read"] },
      memberViews: true,
      component: lazy(() => import("./SavedViewsRoute")),
    },
  ],
});
