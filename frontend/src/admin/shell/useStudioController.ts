/** Studio session/controller: authentication context, tenant/staging state and chat commands. */
import { hostnameShop } from "../../shared/api/shop-scope";
import { browserCredential } from "../../shared/api/browser-session";
import { useCallback, useEffect, useRef, useState } from "react";
import { type AppSurface } from "../../shared/apps/AppSurfaces";
import { useConnectedText } from "../../shared/i18n/connected-i18n";
import { useLocale } from "../../shared/i18n/i18n";
import { useWorkbenchText } from "../../shared/i18n/workbench-i18n";
import { type Environment } from "../../../../components/studio/ui/admin/environments/EnvironmentManager";
import type { Message, Overview, Provider, StudioNotice } from "./studio-types";

import { useDesignHandoff } from "./useDesignHandoff";
import { useEntityNavigation } from "./useEntityNavigation";
import { canOpenStudio, firstStudioEntry } from "./permissions";
import { useStudioNavigation } from "./navigation";
import { useStudioRequests } from "./requests";
import { useRead, useInvalidateRead } from "./useRead";
import { useServerHealth } from "./useServerHealth";
import { useStudioPermissions } from "./useStudioPermissions";
import { useStudioAccess } from "./useStudioAccess";
import { useChatTurns } from "./useChatTurns";
import { useStudioEnvironment } from "./useStudioEnvironment";
import { useStudioTheme } from "./useStudioTheme";
import { useCopilotDock } from "../../../../components/intelligence/ui/admin/assistant/useCopilotDock";
import {
  activeBusinessLines,
  extractActiveCommitments,
  extractActiveOfferPlanLines,
} from "../../shared/commerce/activeOfferPlan";
import { useAgentWorkspaceContext } from "./useAgentWorkspaceContext";

export function useStudioController({
  onChanged,
  onExit,
}: {
  onChanged: () => Promise<void>;
  onExit: () => void;
}) {
  const { w } = useWorkbenchText();
  const { x } = useConnectedText();
  const { locale, setLocale, t, date } = useLocale();
  const { serverReady, serverVersion } = useServerHealth();
  const [access, setAccess] = useState<string[]>([]);
  const [environments, setEnvironments] = useState<Environment[]>([]);
  const [token, setToken] = useState(browserCredential);
  const [workspace, setWorkspace] = useState(
    () =>
      hostnameShop() ??
      new URLSearchParams(location.search).get("shop") ??
      sessionStorage.getItem("rac-user-workspace") ??
      "nord-atelier",
  );
  const [environment, setEnvironment] = useStudioEnvironment(workspace);
  useEffect(() => {
    if (token && !new URLSearchParams(location.search).has("shop")) {
      const url = new URL(location.href);
      url.searchParams.set("shop", workspace);
      history.replaceState(null, "", url);
    }
  }, [token, workspace]);
  const designHandoff = useDesignHandoff(workspace, token);
  const [workspaceName, setWorkspaceName] = useState(workspace);
  const [connectionEstablished, setConnected] = useState(false);
  const [connectionPending, setConnectionPending] = useState(false);
  const [connectionAttempt, setConnectionAttempt] = useState(0);

  const connectionScope = useRef("");
  const scope = JSON.stringify([workspace, environment]);
  const sameScope = connectionScope.current === scope;
  // Mask the previous shop/sandbox before effects start its replacement request.
  const connected = connectionEstablished && sameScope;
  const [role, setRole] = useState("viewer");
  const [providers, setProviders] = useState<Provider[]>([]);
  const [provider, setProvider] = useState("platform");
  const [model, setModel] = useState("");
  const [conversations, setConversations] = useState<
    { id: string; title: string }[]
  >([]);
  const [id, setId] = useState<string>();
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const [pendingText, setPendingText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState<StudioNotice>();
  const [settings, setSettings] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [appSurface, setAppSurface] = useState<AppSurface | null>(null);
  useEffect(() => setAppSurface(null), [workspace, environment]);
  const [data, setData] = useState<Overview>();
  const [focus, setFocus] = useState("lamp");
  const [menu, setMenu] = useState(false);
  const [theme, setTheme] = useStudioTheme();
  const [updated, setUpdated] = useState("");
  const bottom = useRef<HTMLDivElement>(null);
  const composer = useRef<HTMLTextAreaElement>(null);
  const { liveRequest, request } = useStudioRequests(
    token,
    workspace,
    environment,
    locale,
  );
  const modelsQuery = useRead<unknown>(
    connected ? request : undefined,
    "/store-api/commerce/models",
    { enabled: connected, staleMs: 60_000 },
  );
  const invalidateModels = useInvalidateRead(request);
  const scopeKey = JSON.stringify([workspace, environment]);
  const [modelFocus, setModelFocus] = useState<{ scope: string; id: string }>();
  const focusedModelId =
    modelFocus?.scope === scopeKey ? modelFocus.id : undefined;
  const selectBusinessModel = (id: string, reload = false) => {
    setModelFocus({ scope: scopeKey, id });
    if (reload) invalidateModels("/store-api/commerce/models");
  };
  const { tabLabel, nav } = useStudioNavigation();
  const navigation = useEntityNavigation(
    scope,
    (connected ? nav.filter((n) => canOpenStudio(n.id, access)) : nav).map(
      (n) => n.id,
    ),
  );
  const { tab, view } = navigation;
  const agentWorkspace = useAgentWorkspaceContext(
    JSON.stringify([scope, token]),
    tab,
    navigation.entityTarget,
    appSurface?.app,
  );
  const selectTab: typeof navigation.selectTab = (id, nextView) => {
    if (id === "assistant") agentWorkspace.remember();
    setAppSurface(null);
    navigation.selectTab(id, nextView);
  };
  const auth = useStudioAccess(
    token,
    setToken,
    workspace,
    setWorkspace,
    connected,
    liveRequest,
  );
  // The models the shop runs are saved shop state; the focus above only previews one in this session.
  const activeModelsQuery = useRead<unknown>(
    auth.active ? request : undefined,
    "/api/merchant/commerce/models/active",
    { staleMs: 60_000 },
  );
  const reloadActiveModels = () =>
    invalidateModels("/api/merchant/commerce/models/active");
  // Until the first answer the sidebar waits instead of reordering under the pointer; a failed read shows every area.
  const navigationReady =
    activeModelsQuery.data !== undefined || !!activeModelsQuery.error;
  const businessLines = activeBusinessLines(activeModelsQuery.data);
  const activeCommitments = extractActiveCommitments(businessLines);
  const activeOfferPlanLines = !connected
    ? []
    : businessLines.length && !focusedModelId
      ? businessLines
      : extractActiveOfferPlanLines(modelsQuery.data, {
          modelId: focusedModelId,
        });
  const copilot = useCopilotDock(
    JSON.stringify([scope, token, auth.identity?.user.id]),
    connected && !auth.expired && canOpenStudio("assistant", access),
  );
  useStudioPermissions(
    !!auth.identity,
    auth.expired,
    connected,
    request,
    access,
    setAccess,
    () => {
      setData(undefined);
      setMessages([]);
      setConversations([]);
      setProviders([]);
      setId(undefined);
      setAppSurface(null);
      setConnectionAttempt((v) => v + 1);
    },
  );
  useEffect(() => {
    if (connected && navigationReady && !canOpenStudio(tab, access, view)) {
      const first = firstStudioEntry(access, activeCommitments);
      if (first) selectTab(first.id, first.view);
    }
  }, [connected, navigationReady, access, tab, view]);
  const refreshEnvironments = useCallback(
    async () =>
      setEnvironments((await liveRequest("/api/environments")).environments),
    [liveRequest],
  );
  useEffect(() => {
    setEnvironments([]);
  }, [workspace]);
  useEffect(() => {
    if (auth.active) void refreshEnvironments().catch(() => {});
  }, [auth.active, refreshEnvironments]);
  const refresh = useCallback(async () => {
    setData(await request("/api/merchant/overview"));
    const current = await request("/api/auth/access");
    setAccess(current.permissions);
    setConversations(
      canOpenStudio("assistant", current.permissions)
        ? (await request("/api/agent/conversations")).conversations
        : [],
    );
    setUpdated(new Date().toISOString());
    window.dispatchEvent(new Event("commerce.apps.changed"));
  }, [request]);
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    setNotice(undefined);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    let active = true;
    if (!auth.active) {
      setConnectionPending(false);
      return;
    }
    // shell-effect: the connection handshake verifies access first and only then
    // loads the shell's own state, deciding together whether Studio is connected.
    // Refresh translated context without unmounting open editors. Auth and
    // tenant/environment changes still require a newly verified connection.
    if (connectionScope.current !== scope) setConnected(false);
    connectionScope.current = scope;
    setConnectionPending(true);
    request("/api/auth/access")
      .then(async (current) => {
        if (!active) return;
        setAccess(current.permissions);
        const permissions: string[] = current.permissions;
        return Promise.all([
          canOpenStudio("assistant", permissions)
            ? request("/api/agent/providers")
            : Promise.resolve({ providers: [] }),
          request("/api/merchant/overview"),
          canOpenStudio("assistant", permissions)
            ? request("/api/agent/conversations")
            : Promise.resolve({ conversations: [] }),
          liveRequest("/api/auth/session"),
        ]);
      })
      .then((result) => {
        if (!result) return;
        const [providerData, overview, history, session] = result;
        if (!active) return;
        const ps: Provider[] = providerData.providers;
        setProviders(ps);
        setModel(
          ps.find((p) => p.id === provider)?.model ?? ps[0]?.model ?? "",
        );
        setData(overview);
        setConversations(history.conversations);
        setWorkspaceName(
          session.workspaces.find(
            (w: { id: string; name: string }) => w.id === workspace,
          )?.name ?? workspace,
        );
        setRole(
          session.workspaces.find(
            (w: { id: string; role: string }) => w.id === workspace,
          )?.role ?? "viewer",
        );
        setUpdated(new Date().toISOString());
        setConnected(true);
        setError("");
      })
      .catch((e) => {
        if (active && (e as { status?: number }).status !== 401) {
          setConnected(false);
          setError(e instanceof Error ? e.message : String(e));
          setData(undefined);
        }
      })
      .finally(() => {
        if (active) setConnectionPending(false);
      });
    return () => {
      active = false;
    };
  }, [request, auth.active, workspace, environment, token, connectionAttempt]);
  useEffect(() => {
    if (tab === "assistant" || copilot.open)
      bottom.current?.scrollIntoView({ block: "nearest" });
  }, [messages, busy, tab, copilot.open]);
  const chat = useChatTurns({
    scope: JSON.stringify([
      scope,
      auth.identity?.user.id,
      auth.expired,
      locale,
    ]),
    request,
    connected,
    busy,
    id,
    setId,
    messages,
    setMessages,
    draft,
    setDraft,
    setPendingText,
    provider,
    model,
    workspaceContext: agentWorkspace.workspaceContext,
    run,
    refresh,
    onOpen: () => {
      copilot.show();
      setMenu(false);
    },
    onNew: () => {
      copilot.show();
      setMenu(false);
      composer.current?.focus();
    },
  });
  const intent = (text: string) => {
    agentWorkspace.remember();
    copilot.show();
    setDraft(text);
    setMenu(false);
    requestAnimationFrame(() => composer.current?.focus());
  };
  const apply = async (m: Message) => {
    const result = await chat.apply(m);
    if (!result) return;
    await onChanged();
    if (result.current()) setNotice(result.notice);
  };
  const onProduct = (productId: string) => setFocus(productId);
  const selected =
    data?.products.find((p) => p.id === focus) ||
    (!focus ? data?.products[0] : undefined);

  return {
    copilot,
    workspaceContext: agentWorkspace.workspaceContext,
    ...navigation,
    ...designHandoff,
    onExit,
    onChanged,
    locale,
    setLocale,
    t,
    date,
    serverReady,
    serverVersion,
    tabLabel,
    nav,
    access,
    setAccess,
    environments,
    setEnvironments,
    environment,
    setEnvironment,
    token,
    setToken,
    workspace,
    setWorkspace,
    workspaceName,
    setWorkspaceName,
    connected,
    connectionPending: auth.active && (connectionPending || !sameScope),
    retryConnection: () => setConnectionAttempt((n) => n + 1),
    setConnected,
    sessionExpired: auth.expired,
    auth,
    role,
    setRole,
    providers,
    setProviders,
    provider,
    setProvider,
    model,
    setModel,
    conversations,
    setConversations,
    id,
    setId,
    messages,
    setMessages,
    draft,
    setDraft,
    pendingText,
    setPendingText,
    busy: busy || chat.active,
    savedRun: chat.savedRun,
    progressUnavailable: chat.progressUnavailable,
    controlRun: chat.controlRun,
    developNeed: chat.developNeed,
    takeBack: chat.takeBack,
    setBusy,
    error,
    setError,
    notice,
    setNotice,
    settings,
    setSettings,
    previewOpen,
    setPreviewOpen,
    appSurface,
    setAppSurface,
    activeOfferPlanLines,
    activeCommitments,
    navigationReady,
    reloadActiveModels,
    focusedModelId,
    selectBusinessModel,
    selectTab,
    data,
    setData,
    focus,
    setFocus,
    menu,
    setMenu,
    theme,
    setTheme,
    updated,
    setUpdated,
    bottom,
    composer,
    liveRequest,
    request,
    refreshEnvironments,
    refresh,
    run,
    load: chat.load,
    newChat: chat.newChat,
    intent,
    send: chat.send,
    apply,
    mergeOf: chat.mergeOf,
    onProduct,
    selected,
    w,
    x,
  };
}
export type StudioController = ReturnType<typeof useStudioController>;
