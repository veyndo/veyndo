/** Studio extension of the extensibility console: bulk exports and custom types in the developer console slot. */
import { lazy } from "react";
import {
  contribute,
  defineStudioExtension,
} from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "extensibility",
  contributions: [
    contribute({
      id: "extensibility.exports",
      kind: "page-slot",
      location: "admin.developer.console",
      component: lazy(() => import("./BulkExports")),
    }),
    contribute({
      id: "extensibility.custom-types",
      kind: "page-slot",
      location: "admin.developer.console",
      rights: { any: ["developer.read", "developer.manage"] },
      component: lazy(() => import("./CustomTypes")),
    }),
  ],
});
