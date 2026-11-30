/** Independent platform control plane: personal operator access, bounded statistics and audited shop creation in one responsive, themed workspace. */
import type { Session } from "../shared/api/account-types";
import PlatformAI from "./PlatformAI";
import PlatformInfrastructure from "./PlatformInfrastructure";
import PlatformShopDetail from "./PlatformShopDetail";
import PlatformSidebar, {
  type PlatformView,
  usePlatformViewTitle,
} from "./PlatformSidebar";
import {
  Button,
  Card,
  EmptyState,
  IconButton,
  Notice,
  Select,
  Spinner,
} from "../kit/ui";
import Icon from "../shared/ui/Icon";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import { useEffect, useRef, useState } from "react";
import { useLocale } from "../shared/i18n/i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import {
  PlatformError,
  platformRequest as request,
  type Audit,
  type Operator,
  type Overview,
  type ShopDetail,
  type ShopPage,
} from "./platform-api";
import PlatformDashboard from "./PlatformDashboard";
import PlatformLanguage from "./PlatformLanguage";
import PlatformShops, { CreateShop, type NewShop } from "./PlatformShops";
import PlatformSignIn from "./PlatformSignIn";
import AccountSecurity from "../shared/auth/AccountSecurity";
import "./styles/platform.css";
import {
  activateBrowserSession,
  browserCredential,
  forgetLegacyCredentials,
} from "../shared/api/browser-session";
const storage = "rac-platform-token";
const themeStorage = "rac-platform-theme";
/** Presentation preference only; follows the system until the operator chooses. */
function usePlatformTheme() {
  const [theme, setTheme] = useState<"light" | "dark">(() => {
    const saved = localStorage.getItem(themeStorage);
    if (saved === "light" || saved === "dark") return saved;
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  });
  return [
    theme,
    () => {
      const next = theme === "dark" ? "light" : "dark";
      localStorage.setItem(themeStorage, next);
      setTheme(next);
    },
  ] as const;
}
export default function PlatformConsole() {
  const a = usePlatformAIText(),
    title = usePlatformViewTitle();
  const [theme, toggleTheme] = usePlatformTheme(),
    [menu, setMenu] = useState(false);
  const t = usePlatformText(),
    { date } = useLocale();
  const [token, setToken] = useState(() => browserCredential(storage)),
    [operator, setOperator] = useState<Operator>(),
    [overview, setOverview] = useState<Overview>(),
    [page, setPage] = useState<ShopPage>(),
    [audit, setAudit] = useState<Audit[]>([]),
    [detail, setDetail] = useState<ShopDetail>();
  const [view, setView] = useState<PlatformView>("overview"),
    [days, setDays] = useState(30),
    [search, setSearch] = useState(""),
    [create, setCreate] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState("");
  const generation = useRef(0);
  const [refresh, setRefresh] = useState(0);
  const fail = (e: unknown) => {
    setError(
      e instanceof PlatformError && e.originNotAdmitted
        ? t("originNotAdmitted")
        : e instanceof PlatformError && (e.status === 401 || e.status === 403)
          ? t("restricted")
          : t("retry"),
    );
  };
  useEffect(() => {
    if (!token) return;
    const current = ++generation.current;
    setBusy(true);
    setError("");
    request<Session>(token, "/api/auth/session")
      .then((session) => {
        if (current !== generation.current)
          throw new Error("Superseded session");
        if (operator && session.user.id !== operator.user.id)
          throw new PlatformError(401);
        activateBrowserSession(session);
        const credential = session.token || token;
        forgetLegacyCredentials();
        return Promise.all([
          request<Operator>(credential, "/api/platform/session"),
          request<Overview>(credential, `/api/platform/overview?days=${days}`),
          request<ShopPage>(
            credential,
            `/api/platform/shops?days=${days}&search=${encodeURIComponent(search)}`,
          ),
          request<{ elements: Audit[] }>(credential, "/api/platform/audit"),
          detail
            ? request<ShopDetail>(
                credential,
                `/api/platform/shops/${detail.id}?days=${days}`,
              )
            : Promise.resolve(undefined),
        ]).then((result) => {
          if (current === generation.current) setToken(credential);
          return result;
        });
      })
      .then(([o, m, s, a, d]) => {
        if (current !== generation.current) return;
        setOperator(o);
        setOverview(m);
        setPage(s);
        setAudit(a.elements);
        if (d) setDetail(d);
      })
      .catch((e) => {
        if (current !== generation.current) return;
        fail(e);
        if (
          e instanceof PlatformError &&
          (e.status === 401 || e.status === 403)
        ) {
          sessionStorage.removeItem(storage);
          setToken("");
          setOperator(undefined);
          setOverview(undefined);
          setPage(undefined);
          setAudit([]);
          setDetail(undefined);
        }
      })
      .finally(() => {
        if (current === generation.current) setBusy(false);
      });
    return () => {
      generation.current++;
    };
  }, [token, days, search, refresh]);
  const logout = async () => {
    try {
      await request(token, "/api/auth/logout", {});
    } catch (e) {
      fail(e);
      return;
    }
    generation.current++;
    forgetLegacyCredentials();
    setToken("");
    setOperator(undefined);
    setOverview(undefined);
    setPage(undefined);
    setAudit([]);
    setDetail(undefined);
    setCreate(false);
    setError("");
    setNotice("");
    setBusy(false);
  };
  const run = async (task: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError("");
    const current = generation.current;
    try {
      await task();
    } catch (e) {
      if (current === generation.current) fail(e);
    } finally {
      if (current === generation.current) setBusy(false);
    }
  };
  const provision = async (body: NewShop) =>
    run(async () => {
      await request(token, "/api/platform/shops", body);
      setCreate(false);
      setNotice(t("success"));
      setView("shops");
      setSearch(body.id);
      setPage(
        await request(
          token,
          `/api/platform/shops?days=${days}&search=${encodeURIComponent(body.id)}`,
        ),
      );
      setOverview(await request(token, `/api/platform/overview?days=${days}`));
      setAudit(
        (await request<{ elements: Audit[] }>(token, "/api/platform/audit"))
          .elements,
      );
    });
  if (!operator)
    return (
      <div className="platform-theme" data-theme={theme}>
        <PlatformSignIn
          loading={busy}
          error={error}
          onAuthenticated={(value) => {
            forgetLegacyCredentials();
            setError("");
            setToken(value);
          }}
        />
      </div>
    );
  const periodic = view === "overview" || view === "shops" || !!detail;
  return (
    <div className="platform-theme" data-theme={theme}>
      <div className="platform-console">
        <PlatformSidebar
          operator={operator}
          view={view}
          open={menu}
          theme={theme}
          onTheme={toggleTheme}
          onClose={() => setMenu(false)}
          onLogout={logout}
          onView={(v) => {
            setView(v);
            setMenu(false);
            setNotice("");
            setDetail(undefined);
            setCreate(false);
          }}
        />
        {menu && (
          <div
            className="platform-scrim"
            aria-hidden="true"
            onClick={() => setMenu(false)}
          />
        )}
        <div className="platform-main">
          <header className="platform-topbar">
            <IconButton
              className="platform-menu-open"
              tone="ghost"
              label={a("menu")}
              icon={<Icon name="menu" size={20} />}
              aria-expanded={menu}
              onClick={() => setMenu(true)}
            />
            <div className="platform-heading">
              <small>{t("title")}</small>
              <h1>
                {create ? t("create") : detail ? detail.name : title(view)}
              </h1>
            </div>
            <div className="platform-actions">
              {busy && <Spinner label={t("loading")} />}
              <PlatformLanguage />
              {periodic && (
                <Select
                  aria-label={a("period")}
                  value={days}
                  onChange={(e) => {
                    setDays(Number(e.target.value));
                    setDetail(undefined);
                  }}
                >
                  {[7, 30, 90].map((d) => (
                    <option key={d} value={d}>
                      {d} {t("days")}
                    </option>
                  ))}
                </Select>
              )}
              <IconButton
                label={t("refresh")}
                icon={<Icon name="refresh" size={18} />}
                disabled={busy}
                onClick={() => setRefresh((x) => x + 1)}
              />
              <Button
                tone="primary"
                icon={<Icon name="plus" size={16} />}
                onClick={() => {
                  setView("shops");
                  setDetail(undefined);
                  setCreate(true);
                }}
              >
                {t("create")}
              </Button>
            </div>
          </header>
          <main className="platform-page">
            {error && <Notice tone="danger">{error}</Notice>}
            {notice && <Notice tone="positive">{notice}</Notice>}
            {create ? (
              <CreateShop
                busy={busy}
                onCreate={(body) => void provision(body)}
                onCancel={() => setCreate(false)}
              />
            ) : detail && overview ? (
              <>
                <div>
                  <Button
                    tone="ghost"
                    size="sm"
                    icon={<Icon name="chevron-left" size={16} />}
                    onClick={() => setDetail(undefined)}
                  >
                    {t("back")}
                  </Button>
                </div>
                <PlatformShopDetail
                  data={detail}
                  token={token}
                  onChanged={() =>
                    void run(async () => {
                      setDetail(
                        await request(
                          token,
                          `/api/platform/shops/${detail.id}?days=${days}`,
                        ),
                      );
                      setRefresh((x) => x + 1);
                    })
                  }
                />
                <PlatformDashboard data={overview} detail={detail} />
              </>
            ) : view === "overview" && overview ? (
              <PlatformDashboard data={overview} />
            ) : view === "shops" && page ? (
              <PlatformShops
                page={page}
                busy={busy}
                onSearch={setSearch}
                onCreate={() => setCreate(true)}
                onMore={() =>
                  void run(async () => {
                    const more = await request<ShopPage>(
                      token,
                      `/api/platform/shops?days=${days}&search=${encodeURIComponent(search)}&after=${encodeURIComponent(page.nextCursor || "")}`,
                    );
                    setPage({
                      ...more,
                      elements: [...page.elements, ...more.elements],
                    });
                  })
                }
                onDetail={(s) =>
                  void run(async () =>
                    setDetail(
                      await request(
                        token,
                        `/api/platform/shops/${s.id}?days=${days}`,
                      ),
                    ),
                  )
                }
              />
            ) : view === "ai" ? (
              <PlatformAI key={refresh} token={token} />
            ) : view === "infrastructure" ? (
              <PlatformInfrastructure key={refresh} token={token} />
            ) : view === "security" ? (
              <Card>
                <AccountSecurity
                  token={token}
                  onLogout={() => void logout()}
                  onSession={(session) => {
                    if (!session.token) return;
                    activateBrowserSession(session);
                    forgetLegacyCredentials();
                    setToken(session.token);
                  }}
                />
              </Card>
            ) : view === "activity" ? (
              audit.length ? (
                <Card>
                  <div className="platform-table-scroll">
                    <table className="platform-table">
                      <thead>
                        <tr>
                          <th>{t("created")}</th>
                          <th>{t("action")}</th>
                          <th>{t("shops")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {audit.map((entry) => (
                          <tr key={entry.id}>
                            <td>{date(entry.time)}</td>
                            <td>
                              {(
                                {
                                  "shop.created": t("shopCreated"),
                                  "operator.grant": t("operatorGranted"),
                                  "operator.revoke": t("operatorRevoked"),
                                  "operator.bootstrap": t("operatorBootstrap"),
                                } as Record<string, string>
                              )[entry.action] || entry.action}
                            </td>
                            <td>
                              {entry.shop ? <code>{entry.shop}</code> : "—"}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </Card>
              ) : (
                <EmptyState title={t("noActivity")}>
                  {a("noActivityHint")}
                </EmptyState>
              )
            ) : null}
            {overview && (
              <footer className="platform-footer">
                {t("fresh")}: {date(overview.generatedAt)}
              </footer>
            )}
          </main>
        </div>
      </div>
    </div>
  );
}
