/** Studio route wrapper for the Modular Commerce Admin workspace with scoped Glass -> Experience Designer proposal handoff. */
import ModularCommerceManager from "./ModularCommerceManager";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";

export default function ModularCommerceRoute() {
  const {
    request,
    token,
    environment,
    workspace,
    setDesignProposal,
    focusedModelId,
    selectBusinessModel,
    selectTab,
  } = useStudio();
  return (
    <ModularCommerceManager
      request={request}
      focusedModelId={focusedModelId}
      selectBusinessModel={selectBusinessModel}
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
