/** StudioHeader: focused Studio view; state and commands come from the session-scoped controller. */
import { Button } from "../../kit/ui";
import { useShopText } from "../../shared/i18n/shop-i18n";
import { surfaceLabel } from "../../shared/apps/AppSurfaces";
import { locales } from "../../shared/i18n/i18n";
import "../../shared/styles/workbench.css";
import Icon from "../../shared/ui/Icon";
import "../styles/operations.css";
import "../styles/studio.css";

import { canOpenStudio } from "./permissions";
import { useStudio } from "./StudioContext";
import { useExperienceUIText } from "../../shared/i18n/experience-ui-i18n";

export default function StudioHeader() {
  const { s } = useShopText();
  const { u } = useExperienceUIText();
  const {
    t,
    copilot,
    access,
    setMenu,
    menu,
    workspaceName,
    appSurface,
    locale,
    tabLabel,
    tab,
    view,
    connected,
    connectionPending,
    retryConnection,
    auth,
    w,
    environment,
    setEnvironment,
    setId,
    setMessages,
    environments,
    setPreviewOpen,
    selected,
    x,
    setLocale,
    setTheme,
    theme,
    busy,
    run,
    refresh,
    selectTab,
  } = useStudio();
  return (
    <header className="studio-topbar">
      <div>
        <button
          className="icon-button mobile-menu"
          aria-label={t("studio")}
          aria-expanded={menu}
          onClick={() => setMenu(!menu)}
        >
          <Icon name="menu" />
        </button>
        <span className="breadcrumb">
          {workspaceName} <span>/</span>{" "}
          <strong>
            {appSurface
              ? surfaceLabel(appSurface, locale)
              : tabLabel(tab, view)}
          </strong>
        </span>
      </div>
      <div className="topbar-actions">
        <Button
          type="submit"
          className="studio-signout"
          aria-label={s("logout")}
          onClick={auth.logout}
        >
          <Icon name="logout" size={18} />
          <span>{s("logout")}</span>
        </Button>
        {canOpenStudio("assistant", access) && (
          <button
            className="copilot-launch"
            aria-label={u("copilot")}
            aria-expanded={
              tab === "assistant" && !appSurface ? true : copilot.open
            }
            aria-controls={
              tab === "assistant" && !appSurface
                ? "studio-message"
                : "workspace-copilot"
            }
            onClick={() =>
              tab === "assistant" && !appSurface
                ? document.getElementById("studio-message")?.focus()
                : copilot.toggle()
            }
          >
            <Icon name="spark" size={18} />
            <span>{u("copilot")}</span>
          </button>
        )}
        {auth.active && access.includes("environments.read") && (
          <select
            className="environment-switch"
            aria-label={w("environments")}
            title={environments.find((e) => e.id === environment)?.name}
            value={environment}
            disabled={connectionPending}
            onChange={(e) => {
              setEnvironment(e.target.value);
              setId(undefined);
              setMessages([]);
            }}
          >
            <option value="">{w("live")}</option>
            {environments.map((e) => (
              <option key={e.id} value={e.id}>
                {e.name}
              </option>
            ))}
          </select>
        )}
        {selected && (
          <button
            className="icon-button mobile-preview-button"
            aria-label={t("livePreview")}
            onClick={() => setPreviewOpen(true)}
          >
            <Icon name="box" />
          </button>
        )}
        <span className="connection-state">
          <i className={connected ? "on" : ""} />
          {connected
            ? t("connected")
            : auth.active
              ? x(connectionPending ? "loadingWorkspace" : "serverUnavailable")
              : x("studioSignedOut")}
        </span>
        <select
          aria-label={t("language")}
          value={locale}
          onChange={(e) => setLocale(e.target.value as typeof locale)}
        >
          {Object.entries(locales).map(([code, name]) => (
            <option key={code} value={code}>
              {name}
            </option>
          ))}
        </select>
        <button
          className="icon-button"
          aria-label={t("theme")}
          onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
        >
          <Icon name={theme === "dark" ? "sun" : "moon"} />
        </button>
        {auth.active ? (
          <button
            className="icon-button"
            aria-label={t("refresh")}
            disabled={busy || connectionPending}
            onClick={() => (connected ? run(refresh) : retryConnection())}
          >
            <Icon name="refresh" size={18} />
          </button>
        ) : (
          <Button
            tone="primary"
            aria-label={x("studioSignIn")}
            disabled={busy || connectionPending}
            onClick={() => (connected ? run(refresh) : selectTab("users"))}
          >
            <Icon name="link" size={16} />
            <span>{x("studioSignIn")}</span>
          </Button>
        )}
      </div>
    </header>
  );
}
