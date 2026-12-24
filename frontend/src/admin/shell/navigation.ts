/** Typed Studio route ids, their locale-specific labels and the navigation entries the extensions register. */
import { useSetupText } from "../../../../components/studio/ui/admin/setup/setup-i18n";
import { useCommerceNavText } from "./commerce-nav-i18n";
import { useB2BText } from "../../shared/i18n/b2b-i18n";
import { useMerchantPaymentText } from "../../../../components/payments/ui/admin/payments/merchant-payments-i18n";
import { useAgentPaymentText } from "../../../../components/payments/ui/admin/payments/agent-payments-i18n";
import { usePersonalAgentText } from "../../../../components/customers/ui/admin/customers/personal-agents-i18n";
import { useLocale } from "../../shared/i18n/i18n";
import { useOperationsText } from "../../shared/i18n/operations-i18n";
import { useWorkbenchText } from "../../shared/i18n/workbench-i18n";
import { type IconName } from "../../shared/ui/Icon";
import { useWorkspaceText } from "../../../../components/studio/ui/admin/workspace/workspace-i18n";
import { studioRegistry } from "./registry/first-party";
import { useHealthText } from "../../../../components/studio/ui/admin/health/health-i18n";
import { useImportText } from "../../../../components/studio/ui/admin/imports/imports-i18n";
import { useViewText } from "../../../../components/studio/ui/admin/views/views-i18n";
import { useMandateText } from "../../../../components/identity/ui/admin/mandates/mandates-i18n";
import { useModularText } from "../../../../components/orders/ui/admin/modular/modular-i18n";
export type Tab =
  | "setup"
  | "workspace"
  | "design"
  | "assistant"
  | "overview"
  | "knowledge"
  | "agents"
  | "commerce"
  | "users"
  | "apps"
  | "storyfronts"
  | "developers"
  | "environments"
  | "automation"
  | "productData"
  | "orders"
  | "payments"
  | "modularCommerce"
  | "customers"
  | "channels"
  | "pos"
  | "b2b"
  | "b2bQuotes"
  | "agentPayments"
  | "personalAgents"
  | "shopHealth"
  | "imports"
  | "savedViews"
  | "mandates";

/** Every registered area with its icon; `studioRegistry.navigation` decides what the sidebar lists. */
const nav: { id: Tab; icon: IconName }[] = studioRegistry.routes.map(
  ({ id, icon }) => ({ id, icon }),
);

export function useStudioNavigation() {
  const { t } = useLocale();
  const setup = useSetupText();
  const personal = useWorkspaceText();
  const area = useCommerceNavText();
  const pay = useMerchantPaymentText();
  const ap = useAgentPaymentText();
  const pa = usePersonalAgentText();
  const b = useB2BText();
  const { w } = useWorkbenchText();
  const { o } = useOperationsText();
  const health = useHealthText(),
    imports = useImportText(),
    views = useViewText(),
    { m: mandates } = useMandateText(),
    { m, viewName } = useModularText();
  /** The localized name of an area, or of the business view of it that is open. */
  const tabLabel = (id: Tab, view?: string): string => {
    if (id === "modularCommerce") return view ? viewName(view) : m("title");
    if (id === "shopHealth") return health("title");
    if (id === "imports") return imports("title");
    if (id === "savedViews") return views("title");
    if (id === "mandates") return mandates("title");
    if (id === "setup") return setup("title");
    if (id === "workspace") return personal("title");
    if (id === "design") return personal("design");
    if (id === "b2b") return b("title");
    if (id === "b2bQuotes") return area("negotiation");
    if (id === "pos") return area("register");
    if (id === "payments") return pay("title");
    if (id === "agentPayments") return ap("title");
    if (id === "personalAgents") return pa("title");
    if (id === "channels") return w("channels");
    if (id === "commerce") return t("settings");
    if (id === "orders" || id === "customers") return o(id);
    if (
      id === "storyfronts" ||
      id === "developers" ||
      id === "environments" ||
      id === "automation" ||
      id === "productData"
    )
      return w(id);
    return t(id);
  };
  return { tabLabel, nav };
}
