/** Studio extension of the merchant shop health page: measured requests, limits and warnings of the shop. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "health",
  routes: [
    {
      id: "shopHealth",
      icon: "gauge",
      group: "workspace",
      requires: "connection",
      rights: { any: ["overview.read"] },
      component: lazy(() => import("./ShopHealthRoute")),
    },
  ],
});
