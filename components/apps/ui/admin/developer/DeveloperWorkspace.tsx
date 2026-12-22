/** Dedicated app, API, component and system workspaces retain App Studio state while switching between them. */
import { Button } from "../../../../../frontend/src/kit/ui";
import { lazy, Suspense, useState } from "react";
import type { ComponentProps } from "react";
import DeveloperView from "./DeveloperView";
import IntegrationKeys from "../../../../identity/ui/admin/team/IntegrationKeys";
import OnxPartners from "./OnxPartners";
import OAuthClients from "../../../../identity/ui/admin/team/OAuthClients";
import WebhookSubscriptions from "./WebhookSubscriptions";
import StudioSlot from "../../../../../frontend/src/admin/shell/registry/StudioSlot";
import AgentControls from "./api/AgentControls";
import ApiExplorer from "./api/ApiExplorer";
import { useApiText } from "./api/api-i18n";
import { useCatalogueText } from "./catalogue/catalogue-i18n";
import { useSystemIndexText } from "./system-index-i18n";
const UICatalogue = lazy(() => import("./catalogue/UICatalogue"));
const SystemIndex = lazy(() => import("./SystemIndex"));
const NativeModules = lazy(() => import("./NativeModules"));
type Tab = "studio" | "console" | "components" | "system";
import "./api-console.css";
export default function DeveloperWorkspace(
  props: ComponentProps<typeof DeveloperView> & { workspace: string },
) {
  const t = useApiText(),
    c = useCatalogueText(),
    { t: systemText } = useSystemIndexText();
  const may = (right: string) => !props.rights || props.rights.includes(right);
  const [tab, setTab] = useState<Tab>(
    may("developer.read") ? "studio" : "console",
  );
  const [homeRevision, setHomeRevision] = useState(0);
  const tabs: Tab[] = may("developer.read")
    ? ["studio", "console", "components"]
    : ["console"];
  if (may("apps.read")) tabs.push("system");
  const label = (k: Tab) =>
    k === "components" ? c("tab") : k === "system" ? systemText("tab") : t(k);
  return (
    <>
      <nav className="developer-workspace-tabs workbench-row">
        {tabs.map((k) => (
          <Button
            tone={tab === k ? "primary" : "secondary"}
            type="submit"
            key={k}
            aria-pressed={tab === k}
            onClick={() => {
              setTab(k);
              if (k === "studio") setHomeRevision((v) => v + 1);
            }}
          >
            {label(k)}
          </Button>
        ))}
      </nav>
      <div hidden={tab !== "studio"}>
        {tabs.includes("studio") && (
          <DeveloperView {...props} homeRevision={homeRevision} />
        )}
      </div>
      {tab === "console" && (
        <div className="studio-page api-console">
          <div className="page-intro">
            <h1>{t("console")}</h1>
            <p>{t("intro")}</p>
          </div>
          <IntegrationKeys request={props.request} />
          <OAuthClients request={props.request} />
          <WebhookSubscriptions request={props.request} />
          <StudioSlot location="admin.developer.console" context={{}} />
          <OnxPartners request={props.request} />
          <AgentControls request={props.request} />
          <ApiExplorer request={props.request} workspace={props.workspace} />
        </div>
      )}
      {tab === "components" && (
        <Suspense fallback={<div role="status">…</div>}>
          <UICatalogue />
        </Suspense>
      )}
      {tab === "system" && (
        <Suspense fallback={<div role="status">…</div>}>
          <SystemIndex request={props.request} />
          {may("developer.read") && (
            <NativeModules
              request={props.request}
              mayManage={may("developer.manage")}
            />
          )}
        </Suspense>
      )}
    </>
  );
}
