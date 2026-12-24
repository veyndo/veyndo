/** Design route: opens the site builder designer with the design reference that belongs to the current shop and stage. */
import { forApps } from "../../../../../frontend/src/shared/api/types";
import { lazy } from "react";
import { useScenarioNavigation } from "../../../../../frontend/src/admin/shell/useScenarioNavigation";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";

const ShopDesigner = lazy(
  () =>
    import("../../../../../extensions/apps/site-builder/studio/ShopDesigner"),
);

export default function DesignRoute() {
  const {
    request,
    liveRequest,
    environment,
    workspace,
    workspaceName,
    access,
    designReference,
    designProposal,
    setDesignProposal,
    rebindProposal,
    activeOfferPlanLines,
    selectTab,
    refreshEnvironments,
    setEnvironment,
  } = useStudio();
  const openScenarios = useScenarioNavigation();
  const proposal =
    designProposal?.workspace === workspace &&
    designProposal.environment === (environment || undefined)
      ? designProposal
      : undefined;
  /** Whether the generated page the proposal was written on is still active in the shop it was made in. */
  const isCurrent = proposal?.activeDigest
    ? async () => {
        const scoped = proposal.fromLive ? liveRequest : request;
        const state = await scoped(
          `/api/merchant/commerce/glass/active?surface=${encodeURIComponent(proposal.surface ?? "storefront")}`,
          undefined,
          "GET",
        );
        return (
          (state.deployment?.activeDigest ?? state.activeDigest) ===
          proposal.activeDigest
        );
      }
    : undefined;
  return (
    <ShopDesigner
      request={forApps(request)}
      workspace={environment || workspace}
      shopName={workspaceName}
      rights={access}
      sandbox={!!environment}
      offerPlanLines={activeOfferPlanLines}
      initialReference={
        designReference?.workspace === workspace &&
        designReference.environment === (environment || undefined)
          ? designReference.url
          : undefined
      }
      initialProposal={
        proposal && {
          region: proposal.region,
          page: proposal.page,
          block: proposal.block,
          instruction: proposal.instruction,
          activeDigest: proposal.activeDigest ?? null,
          isCurrent,
        }
      }
      onProposalConsumed={() => setDesignProposal(undefined)}
      onEnvironments={() => selectTab("environments")}
      onTest={(channel) => void openScenarios(channel)}
      onSandbox={async (id, current) => {
        await refreshEnvironments();
        if (current?.() === false) return;
        rebindProposal(id);
        setEnvironment(id);
      }}
    />
  );
}
