/** Stable operator navigation, profile and theme switch; on narrow screens a dismissible drawer. Business state remains in the console owner. */
import Brand from "../shared/ui/Brand";
import Icon, { type IconName } from "../shared/ui/Icon";
import { Button, IconButton } from "../kit/ui";
import { useControlText } from "../shared/i18n/control-i18n";
import { useSecurityText } from "../shared/i18n/security-i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import { useMoveText } from "../shared/i18n/move-i18n";
import type { Operator } from "./platform-api";
export type PlatformView =
  | "overview"
  | "operations"
  | "performance"
  | "capacity"
  | "quality"
  | "shops"
  | "moves"
  | "activity"
  | "ai"
  | "infrastructure"
  | "security";
const items: [PlatformView, IconName][] = [
  ["overview", "gauge"],
  ["operations", "pulse"],
  ["performance", "chart"],
  ["capacity", "layers"],
  ["quality", "check"],
  ["shops", "building"],
  ["moves", "truck"],
  ["ai", "spark"],
  ["infrastructure", "database"],
  ["activity", "history"],
  ["security", "lock"],
];
export function usePlatformViewTitle() {
  const t = usePlatformText(),
    c = useControlText(),
    security = useSecurityText(),
    { m } = useMoveText(),
    o = usePlatformOperationsText();
  const operations = {
    operations: "navOperations",
    performance: "navPerformance",
    capacity: "navCapacity",
    quality: "navQuality",
  } as const;
  return (v: PlatformView) =>
    v in operations
      ? o(operations[v as keyof typeof operations])
      : v === "security"
        ? security("title")
        : v === "moves"
          ? m("moving")
          : v === "ai" || v === "infrastructure"
            ? c(v)
            : t(v as "overview" | "shops" | "activity");
}
export default function PlatformSidebar({
  operator,
  view,
  open,
  theme,
  onView,
  onTheme,
  onClose,
  onLogout,
}: {
  operator: Operator;
  view: PlatformView;
  open: boolean;
  theme: "light" | "dark";
  onView: (v: PlatformView) => void;
  onTheme: () => void;
  onClose: () => void;
  onLogout: () => Promise<void>;
}) {
  const t = usePlatformText(),
    a = usePlatformAIText(),
    title = usePlatformViewTitle();
  return (
    <aside
      className="platform-sidebar"
      data-open={open || undefined}
      aria-label={t("title")}
    >
      <div className="platform-sidebar-head">
        <span className="platform-brand">
          <Brand markOnly />
        </span>
        <strong>{t("title")}</strong>
        <IconButton
          className="platform-menu-close"
          tone="ghost"
          label={a("closeMenu")}
          icon={<Icon name="close" size={18} />}
          onClick={onClose}
        />
      </div>
      <nav aria-label={t("title")}>
        {items.map(([v, icon]) => (
          <button
            type="button"
            key={v}
            aria-current={view === v ? "page" : undefined}
            onClick={() => onView(v)}
          >
            <Icon name={icon} size={18} />
            <span>{title(v)}</span>
          </button>
        ))}
      </nav>
      <div className="platform-profile">
        <span className="platform-avatar" aria-hidden="true">
          {operator.user.name.slice(0, 1).toUpperCase()}
        </span>
        <div>
          <strong>{operator.user.name}</strong>
          <small>{operator.user.email}</small>
        </div>
        <div className="platform-profile-actions">
          <IconButton
            tone="ghost"
            label={a(theme === "dark" ? "themeLight" : "themeDark")}
            icon={<Icon name={theme === "dark" ? "sun" : "moon"} size={18} />}
            onClick={onTheme}
          />
          <Button
            tone="ghost"
            size="sm"
            icon={<Icon name="logout" size={16} />}
            onClick={() => void onLogout()}
          >
            {t("logout")}
          </Button>
        </div>
      </div>
    </aside>
  );
}
