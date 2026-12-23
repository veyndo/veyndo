/** StudioSidebar: focused Studio view; state and commands come from the session-scoped controller. */
import { Fragment } from "react";
import { Button } from "../../kit/ui";
import { AdminAppNavigation } from "../../shared/apps/AppSurfaces";
import "../../shared/styles/workbench.css";
import Icon from "../../shared/ui/Icon";
import Brand, { BRAND } from "../../shared/ui/Brand";
import "../styles/operations.css";
import "../styles/studio.css";

import { canOpenStudio } from "./permissions";
import { studioRegistry } from "./registry/first-party";
import { useStudio } from "./StudioContext";
import { useAppSurfaces } from "../../shared/apps/AppSurfaces";
import SidebarViews from "../../../../components/studio/ui/admin/views/SidebarViews";
import { useCommerceNavText } from "./commerce-nav-i18n";
import type { Tab } from "./navigation";
import { useStudioText } from "../../shared/i18n/studio-ui-i18n";

export default function StudioSidebar() {
  const {
    menu,
    b2bFeatures,
    t,
    selectTab,
    workspaceName,
    busy,
    newChat,
    id,
    access,
    activeCommitments,
    navigationReady,
    appSurface,
    tab,
    view,
    setMenu,
    tabLabel,
    data,
    setAppSurface,
    conversations,
    connected,
    run,
    load,
    onExit,
    serverVersion,
  } = useStudio();
  const { u } = useStudioText(),
    n = useCommerceNavText();
  const surfaces = useAppSurfaces();
  const marketplace = surfaces.find(
    (surface) =>
      surface.app === "marketplaces" &&
      surface.surface.id === "connections" &&
      surface.surface.location === "admin.navigation",
  );
  const go = (id: Tab, view?: string) => {
    selectTab(id, view);
    setMenu(false);
  };
  const selectSurface: Parameters<typeof AdminAppNavigation>[0]["onSelect"] = (
    surface,
  ) => {
    setAppSurface(surface);
    setMenu(false);
  };
  const groups = navigationReady
    ? studioRegistry.navigation(access, activeCommitments)
    : [];
  // A business view opened by link while no active model lists it belongs to its area's own entry.
  const listed = groups.some((group) =>
    group.routes.some((entry) => entry.id === tab && entry.view === view),
  );
  return (
    <aside className={`studio-sidebar ${menu ? "open" : ""}`}>
      <a className="studio-brand" href="#merchant" aria-label={t("studio")}>
        <Brand />
      </a>
      <button
        disabled={!canOpenStudio("users", access)}
        className="workspace-switch"
        onClick={() => selectTab("users")}
      >
        <span className="shop-monogram">
          {workspaceName.slice(0, 1).toUpperCase()}
        </span>
        <span>
          {workspaceName}
          <small>{t("demo")}</small>
        </span>
        <Icon name="settings" size={16} />
      </button>
      <Button
        tone="primary"
        type="submit"
        className="new-conversation"
        disabled={busy || !canOpenStudio("assistant", access)}
        onClick={newChat}
      >
        <Icon name="plus" size={18} />
        {t("newChat")}
      </Button>
      <nav aria-label={t("studio")}>
        {groups.map((group, at) => (
          <Fragment key={group.group}>
            <div className="sidebar-nav-group">
              <span className="sidebar-group-label">{u(group.group)}</span>
              {group.routes.map((n) => {
                const current =
                  !appSurface &&
                  tab === n.id &&
                  (n.view === view || (!listed && !n.view));
                return (
                  <button
                    key={`${n.id}:${n.view ?? ""}`}
                    aria-current={current ? "page" : undefined}
                    className={current ? "active" : ""}
                    onClick={() => go(n.id, n.view)}
                  >
                    <Icon name={n.icon} />
                    <span>{tabLabel(n.id, n.view)}</span>
                    {n.id === "overview" && data?.summary.ordersToday ? (
                      <b>{data.summary.ordersToday}</b>
                    ) : null}
                  </button>
                );
              })}
            </div>
            {/* The member's own lists stand next to the daily business. */}
            {at === 0 && <SidebarViews onGo={() => setMenu(false)} />}
          </Fragment>
        ))}
        {b2bFeatures?.enabled && (
          <details
            className="sidebar-nav-group sidebar-commerce-group"
            open={
              tab === "b2b" ||
              tab === "b2bQuotes" ||
              appSurface?.app === "edi" ||
              undefined
            }
          >
            <summary>
              <Icon name="people" />
              {n("b2b")}
            </summary>
            <button
              onClick={() => go("b2b")}
              aria-current={!appSurface && tab === "b2b" ? "page" : undefined}
            >
              <Icon name="people" />
              {n("companies")}
            </button>
            {b2bFeatures.quotes && canOpenStudio("b2bQuotes", access) && (
              <button
                onClick={() => go("b2bQuotes")}
                aria-current={
                  !appSurface && tab === "b2bQuotes" ? "page" : undefined
                }
              >
                <Icon name="chat" />
                {n("quotes")}
              </button>
            )}
            {b2bFeatures.edi && (
              <AdminAppNavigation
                selected={appSurface}
                onSelect={selectSurface}
                include={(s) => s.app === "edi"}
              />
            )}
          </details>
        )}
        {marketplace && (
          <button
            type="button"
            aria-current={
              appSurface?.app === "marketplaces" ? "page" : undefined
            }
            className={appSurface?.app === "marketplaces" ? "active" : ""}
            onClick={() => selectSurface(marketplace)}
          >
            <Icon name="layers" />
            <span>{n("marketplaces")}</span>
          </button>
        )}
        <AdminAppNavigation
          selected={appSurface}
          onSelect={selectSurface}
          include={(s) => s.app !== "edi" && s.app !== "marketplaces"}
        />
      </nav>
      {access.includes("assistant.use") && (
        <div className="sidebar-conversations">
          <span className="section-label">{t("conversations")}</span>
          {conversations.length ? (
            conversations.map((c) => (
              <button
                key={c.id}
                disabled={busy || !connected}
                title={c.title}
                className={id === c.id ? "selected" : ""}
                onClick={() => run(() => load(c.id))}
              >
                <Icon name="chat" size={15} />
                <span>{c.title}</span>
              </button>
            ))
          ) : (
            <p>{t("conversationEmpty")}</p>
          )}
        </div>
      )}
      <div className="sidebar-bottom">
        <button onClick={onExit}>
          <Icon name="arrow" />
          {t("storefront")}
        </button>
        <a href={BRAND.repository} target="_blank" rel="noreferrer">
          {t("source")}
          {serverVersion && <span>v{serverVersion}</span>}
        </a>
      </div>
    </aside>
  );
}
