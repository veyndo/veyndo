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
  | "imports";

const CORE_ADMIN_TABS: readonly Tab[] = [
  "overview",
  "design",
  "assistant",
  "modularCommerce",
  "apps",
  "developers",
  "users",
];

const COMMITMENT_TABS: Readonly<Record<string, readonly Tab[]>> = {
  deliver: ["productData", "orders", "imports", "channels"],
  loan_and_return: ["modularCommerce", "orders", "channels"],
  reserve_window: ["modularCommerce", "orders", "channels"],
  grant_access: ["modularCommerce", "customers", "payments"],
  provide_service: ["modularCommerce", "orders", "customers"],
  meter_usage: ["modularCommerce", "payments"],
  split_settlement: ["payments", "modularCommerce", "orders"],
  quote_agreement: ["b2b", "b2bQuotes", "modularCommerce"],
};

/** Derives prioritized Admin tabs strictly from declared `offerPlan` commitments and caller rights (zero hardcoded model names). */
export function deriveModelNavTabs(
  allTabs: readonly Tab[],
  activeCommitments: readonly string[],
  rights?: readonly string[],
): Tab[] {
  const allowed = (tab: Tab) => {
    if (!rights) return true;
    if (tab === "payments")
      return (
        rights.includes("payments.read") || rights.includes("payments.manage")
      );
    if (tab === "orders" || tab === "modularCommerce")
      return rights.includes("orders.read");
    if (tab === "productData" || tab === "imports")
      return rights.includes("catalog.read");
    if (tab === "customers") return rights.includes("customers.read");
    if (tab === "apps" || tab === "developers")
      return rights.includes("apps.read");
    return true;
  };
  const prioritized = new Set<Tab>();
  for (const kind of activeCommitments) {
    for (const tab of COMMITMENT_TABS[kind] ?? []) {
      if (allTabs.includes(tab) && allowed(tab)) prioritized.add(tab);
    }
  }
  for (const tab of CORE_ADMIN_TABS) {
    if (allTabs.includes(tab) && allowed(tab)) prioritized.add(tab);
  }
  if (activeCommitments.length === 0) {
    return allTabs.filter(allowed);
  }
  return [
    ...prioritized,
    ...allTabs.filter((tab) => allowed(tab) && !prioritized.has(tab)),
  ];
}

export function useStudioNavigation(activeCommitments: readonly string[] = []) {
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
    { m } = useModularText();
  const tabLabel = (id: Tab): string => {
    if (id === "modularCommerce") return m("title");
    if (id === "shopHealth") return health("title");
    if (id === "imports") return imports("title");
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

  const orderedIds = deriveModelNavTabs(
    studioRegistry.routes.map((r) => r.id),
    activeCommitments,
  );
  const nav: { id: Tab; icon: IconName }[] = orderedIds
    .map((id) => studioRegistry.routes.find((r) => r.id === id))
    .filter((r): r is NonNullable<typeof r> => !!r)
    .map(({ id, icon }) => ({ id, icon }));

  return { tabLabel, nav };
}
