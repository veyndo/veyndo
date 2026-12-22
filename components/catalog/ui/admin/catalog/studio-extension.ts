/** Studio extension of the product catalogue. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "catalog",
  routes: [
    {
      id: "productData",
      icon: "box",
      group: "commerce",
      requires: "connection",
      rights: { any: ["catalog.read"] },
      business: { commitments: ["deliver"], position: 10 },
      component: lazy(() => import("./ProductDataRoute")),
    },
  ],
});
