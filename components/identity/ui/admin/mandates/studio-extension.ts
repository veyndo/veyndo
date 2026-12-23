/** Studio extension of the mandates: who may spend how much on what, and what another person has to approve. */
import { lazy } from "react";
import { defineStudioExtension } from "../../../../../frontend/src/admin/shell/registry/define";

export default defineStudioExtension({
  id: "mandates",
  routes: [
    {
      id: "mandates",
      icon: "card",
      group: "workspace",
      rights: { any: ["settings.write"] },
      openViews: true,
      component: lazy(() => import("./MandatesRoute")),
    },
  ],
});
