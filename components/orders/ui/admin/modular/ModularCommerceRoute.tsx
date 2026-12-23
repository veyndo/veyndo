/** Studio route of the business-model workspace: one business view, or the whole workspace with the shop's active models and the Glass -> Experience Designer proposal handoff. */
import ActiveBusinessModels from "./ActiveBusinessModels";
import BusinessObjectsView, { type RecordsViewId } from "./BusinessObjectsView";
import ModularCommerceManager from "./ModularCommerceManager";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import StaffTasks from "./StaffTasks";
import { openRecords } from "./record-view";

export default function ModularCommerceRoute() {
  const {
    request,
    token,
    environment,
    workspace,
    access,
    view,
    setDesignProposal,
    focusedModelId,
    selectBusinessModel,
    reloadActiveModels,
    selectTab,
    openEntity,
  } = useStudio();
  if (view === "staff")
    return (
      <StaffTasks
        request={request}
        workspace={environment || workspace}
        onOrder={(id) => openEntity("orders", id)}
      />
    );
  if (view)
    return (
      <BusinessObjectsView
        view={view as RecordsViewId}
        request={request}
        onOpenWorkspace={() => selectTab("modularCommerce")}
        onOrder={(id) => openEntity("orders", id)}
      />
    );
  return (
    <ModularCommerceManager
      request={request}
      focusedModelId={focusedModelId}
      selectBusinessModel={selectBusinessModel}
      settings={
        access.includes("settings.read")
          ? { write: access.includes("settings.write") }
          : undefined
      }
      onOpenRecords={(kind, model) =>
        openRecords(selectTab, kind, model ? { model } : {})
      }
      activeModels={(published) =>
        access.includes("settings.read") && (
          <ActiveBusinessModels
            request={request}
            published={published}
            canWrite={access.includes("settings.write")}
            onSaved={reloadActiveModels}
          />
        )
      }
      headers={{
        Authorization: `Bearer ${token}`,
        "x-tenant": environment || workspace,
      }}
      onStudioProposal={(proposal) => {
        setDesignProposal({
          workspace,
          environment: environment || undefined,
          region: proposal.region,
          page: proposal.page,
          block: proposal.block,
          surface: proposal.surface,
          instruction: proposal.instruction,
          activeDigest: proposal.activeDigest ?? null,
        });
        selectTab("design");
      }}
    />
  );
}
