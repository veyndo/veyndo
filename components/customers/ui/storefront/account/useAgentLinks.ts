/** Account-owned personal-agent links: the pending consent request, the shopper's links and their purchases through the shared Store API, cleared when the customer session changes. */
import { useCallback, useEffect, useState } from "react";
import { shopApi } from "../../../../../frontend/src/shared/api/shop-api";
import { shopScope } from "../../../../../frontend/src/shared/api/shop-scope";
import { customerSessionGeneration } from "../../../../../frontend/src/shared/api/customer-session";

export type AgentScope = "catalog" | "cart" | "purchase" | "orders" | "profile";
export type ApprovalMode = "always" | "over_limit" | "never";
export type Period = "day" | "week" | "month";
export type LinkControls = {
  orderLimitMinor: number | null;
  period: Period;
  periodLimitMinor: number | null;
  currency: string | null;
  approvalMode: ApprovalMode;
};
export type AgentLink = LinkControls & {
  id: string;
  agentId: string;
  agentName: string;
  agentBound: boolean;
  status: "active" | "revoked";
  scopes: AgentScope[];
  revision: number;
  linkedAt: number | null;
  lastUsedAt: number | null;
  revokedAt: number | null;
  purchases: number;
  /** What counts against the limit in the current period; null for a link without a currency. */
  spentMinor: number | null;
  /** What is left of the limit per period; null without one. */
  leftMinor: number | null;
};
export type LinkPurchase = {
  id: string;
  linkId: string;
  agentName: string;
  status: "awaiting_approval" | "approved" | "declined" | "placed" | "released";
  reason: string | null;
  amountMinor: number;
  currency: string;
  summary: { label: string; quantity: number; totalPrice: number }[];
  orderId: string | null;
  createdAt: number;
};
export type LinkRequest = {
  id: string;
  agentId: string;
  agentName: string;
  agentBound: boolean;
  requestedScopes: AgentScope[];
};

/** The consent request the agent's authorization redirect named in the address. */
export function pendingLinkRequest(): string | null {
  return new URLSearchParams(location.search).get("agent_link");
}

export function useAgentLinks(customerId?: string | null) {
  const scope = shopScope(),
    generation = customerSessionGeneration(scope);
  const [links, setLinks] = useState<AgentLink[]>([]),
    [purchases, setPurchases] = useState<LinkPurchase[]>([]),
    [request, setRequest] = useState<LinkRequest | null>(null),
    [requestGone, setRequestGone] = useState(false);
  const [busy, setBusy] = useState(false),
    [failed, setFailed] = useState(false),
    [refresh, setRefresh] = useState(0);
  useEffect(() => {
    let current = true;
    setLinks([]);
    setPurchases([]);
    setFailed(false);
    if (!customerId) return;
    shopApi<{ links: AgentLink[]; purchases: LinkPurchase[] }>(
      "/store-api/account/agent-links",
    )
      .then((v) => {
        if (current && customerSessionGeneration(scope) === generation) {
          setLinks(v.links);
          setPurchases(v.purchases);
        }
      })
      .catch(() => {
        if (current) setFailed(true);
      });
    return () => {
      current = false;
    };
  }, [scope, generation, customerId, refresh]);
  useEffect(() => {
    let current = true;
    const id = pendingLinkRequest();
    setRequest(null);
    setRequestGone(false);
    if (!customerId || !id) return;
    shopApi<LinkRequest>(
      `/store-api/account/agent-links/requests/${encodeURIComponent(id)}`,
    )
      .then((v) => {
        if (current) setRequest(v);
      })
      .catch(() => {
        if (current) setRequestGone(true);
      });
    return () => {
      current = false;
    };
  }, [scope, generation, customerId]);
  const run = useCallback(
    async (work: () => Promise<unknown>) => {
      if (busy) return false;
      setBusy(true);
      setFailed(false);
      try {
        await work();
        setRefresh((v) => v + 1);
        return true;
      } catch {
        setFailed(true);
        return false;
      } finally {
        setBusy(false);
      }
    },
    [busy],
  );
  const answer = async (
    approve: boolean,
    scopes: AgentScope[],
    controls: LinkControls,
  ) => {
    if (!request) return;
    await run(async () => {
      const v = await shopApi<{ redirectUrl: string }>(
        `/store-api/account/agent-links/requests/${encodeURIComponent(request.id)}`,
        { approve, scopes, controls },
      );
      // Back to the agent with its one-time code (or the refusal); the code is not kept here.
      location.assign(v.redirectUrl);
    });
  };
  const link = (id: string) =>
    `/store-api/account/agent-links/${encodeURIComponent(id)}` as const;
  return {
    links,
    purchases,
    request,
    requestGone,
    busy,
    failed,
    answer,
    save: (l: AgentLink, controls: LinkControls) =>
      run(() =>
        shopApi(
          link(l.id),
          { revision: l.revision, controls },
          undefined,
          "PUT",
        ),
      ),
    revoke: (id: string) => run(() => shopApi(`${link(id)}/revoke`, {})),
    remove: (id: string) =>
      run(() => shopApi(link(id), undefined, undefined, "DELETE")),
    decide: (id: string, approve: boolean) =>
      run(() =>
        shopApi(
          `/store-api/account/agent-links/purchases/${encodeURIComponent(id)}`,
          { approve },
        ),
      ),
  };
}
