/** Studio extension registering the Modular Commerce business-model workspace. */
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
      component: lazy(() => import("./ModularCommerceRoute")),
    },
  ],
});
