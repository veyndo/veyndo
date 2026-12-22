/** Studio extension of the import centre: staged catalogue imports of the shop. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "imports",
  routes: [
    {
      id: "imports",
      icon: "layers",
      group: "commerce",
      requires: "connection",
      rights: { any: ["catalog.read"] },
      business: { commitments: ["deliver"], position: 100 },
      component: lazy(() => import("./ImportsRoute")),
    },
  ],
});
