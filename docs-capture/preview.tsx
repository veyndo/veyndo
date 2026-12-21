import "./src/shared/ui/brand.css"
import "./src/shared/styles/workbench.css"
import "./src/storefront/styles/shop.css"
import "./src/admin/styles/operations.css"
import "./src/admin/styles/studio.css"
import "./src/admin/styles/forms.css"
import "./src/admin/styles/workspace-polish.css"
import {createRoot} from "react-dom/client"
import {LocaleProvider} from "./src/shared/i18n/i18n"
import {StorefrontContext} from "./src/storefront/shell/StorefrontContext"
import Shop from "./src/storefront/shell/ModularStorefrontPage"
import Studio from "../components/orders/ui/admin/modular/ModularCommerceManager"
const vi={fn:f=>f}
    const request = vi.fn(async (path: string) => {
      if (path.startsWith("/api/merchant/commerce/tasks/")) {
        return {
          profileId: "combined-messdienst",
          channel: "storefront",
          tasks: [
            {
              id: "orders.manage_obligations",
              module: "orders",
              pattern: "EntitlementList",
              actions: [
                { id: "grant", operation: "commerce.entitlements.grant" },
              ],
            },
          ],
        };
      }
      if (path.startsWith("/api/merchant/commerce/tools/discover")) {
        return {
          tools: [{ name: "commerce.reconcile", description: "Reconcile" }],
        };
      }
      if (path === "/api/merchant/commerce/design/plan") {
        return {
          directions: [
            {
              id: "editorial",
              label: "Editorial Commerce",
              rhythm: "generous-asymmetrical",
              tokens: {
                displayFont: "Instrument Serif",
                contrastRatioBody: 7.2,
              },
            },
            {
              id: "utilitarian",
              label: "Precision Utilitarian",
              rhythm: "compact-tabular",
              tokens: { displayFont: "IBM Plex Sans", contrastRatioBody: 9.1 },
            },
            {
              id: "expressive",
              label: "Bold Expressive",
              rhythm: "high-contrast-modular",
              tokens: { displayFont: "Space Grotesk", contrastRatioBody: 6.4 },
            },
          ],
          audits: [
            { passed: true, openDecisions: [] },
            { passed: true, openDecisions: [] },
            { passed: true, openDecisions: [] },
          ],
        };
      }
      if (path === "/api/merchant/commerce/overview") {
        return {
          models: [
            {
              modelId: "nordmess-bundle",
              version: "1.0.0",
              compiledDigest: "deadbeefcafe01",
            },
          ],
          agreements: [
            {
              agreementId: "agr-nm-1",
              modelId: "nordmess-bundle",
              modelVersion: "1.0.0",
              status: "open",
              openObligations: 1,
            },
          ],
          pools: [
            { resourceKey: "montage-team-a", totalCapacity: 6, unit: "slot" },
          ],
          entitlements: [],
          rentals: [],
          splits: [],
          periodRatings: [],
        };
      }
      if (path === "/mcp") {
        return {
          result: { isError: false, content: [{ text: '{"id":"ent-mcp-1"}' }] },
        };
      }
      if (path === "/api/merchant/commerce/models/compile") {
        return { rootId: "nordmess-custom", digest: "customdigest1234" };
      }
      return { digest: "abcdef123456", operationsCount: 246, modulesCount: 22 };
    });
createRoot(document.getElementById("root")).render(<LocaleProvider>{location.search.includes("studio")?<div className="studio"><Studio request={request}/></div>:<StorefrontContext.Provider value={{shopTenant:"demo",products:[{id:"kit",name:"Field sensor kit",price:149}]}}><Shop initialProfile="rental" locale="en-US"/></StorefrontContext.Provider>}</LocaleProvider>)
