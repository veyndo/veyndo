/** The member's own views and those of their role in the Studio navigation. */
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { canOpenStudio } from "../../../../../frontend/src/admin/shell/permissions";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import { viewTitle, type ViewList } from "./view-model";
import { useViewText } from "./views-i18n";

export default function SidebarViews({ onGo }: { onGo: () => void }) {
  const { request, connected, access, tab, view, appSurface, selectTab } =
    useStudio();
  const v = useViewText();
  const { locale } = useLocale();
  const available = connected && canOpenStudio("savedViews", access);
  const list = useRead<ViewList>(request, "/api/studio/views", {
    enabled: available,
    version: access,
  }).data;
  if (!available) return null;
  const here = !appSurface && tab === "savedViews";
  const entries = (list?.elements ?? []).filter((entry) => entry.forMe);
  const go = (id?: string) => {
    selectTab("savedViews", id);
    onGo();
  };
  return (
    <div className="sidebar-nav-group" role="group" aria-label={v("title")}>
      <span className="sidebar-group-label">{v("title")}</span>
      {entries.map((entry) => {
        const current = here && view === entry.id;
        return (
          <button
            key={entry.id}
            aria-current={current ? "page" : undefined}
            className={current ? "active" : ""}
            onClick={() => go(entry.id)}
          >
            <Icon name="eye" />
            <span>
              {viewTitle(entry.titles, locale, list?.mainLocale ?? "en-GB")}
            </span>
          </button>
        );
      })}
      <button
        aria-current={
          here && !entries.some((entry) => entry.id === view)
            ? "page"
            : undefined
        }
        className={
          here && !entries.some((entry) => entry.id === view) ? "active" : ""
        }
        onClick={() => go()}
      >
        <Icon name="layers" />
        <span>{v("manage")}</span>
      </button>
    </div>
  );
}
