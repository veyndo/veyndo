/** Source-derived static route explorer, runtime app discovery and isolated same-origin read tests. */
import {
  Badge,
  Button,
  Card,
  Field,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import { useState } from "react";
import { useQuery } from "../../../../../../frontend/src/kit/query";
import {
  fillPath,
  routes,
  type ApiPath,
  type Route,
} from "../../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { createStudioRequest } from "../../../../../../frontend/src/admin/shell/requests";
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import { useMeasures } from "../../../../../../frontend/src/shared/i18n/measures";
import { useApiText } from "./api-i18n";
export function routePath(
  route: Pick<Route, "path">,
  params: Record<string, string>,
): ApiPath {
  // A catalogue route with its parameters filled is a catalogued path.
  return fillPath(route.path, params) as ApiPath;
}
const reads = (r: Route) =>
  r.method === "GET" &&
  r.path !== "/api/auth/logout" &&
  r.path !== "/mcp" &&
  !r.path.endsWith(".js") &&
  !r.path.endsWith("/pdf") &&
  !r.path.includes("/company-logo/") &&
  !r.path.includes("/downloads/") &&
  !r.path.startsWith("/api/platform/") &&
  !r.path.includes("/assets/");
export default function ApiExplorer({
  request,
  workspace,
}: {
  request: RequestFn;
  workspace: string;
}) {
  const t = useApiText(),
    { locale } = useLocale(),
    { milliseconds } = useMeasures();
  const [search, setSearch] = useState(""),
    [selected, setSelected] = useState<Route>(
      routes.find(
        (r) => r.path === "/api/merchant/products" && r.method === "GET",
      )!,
    ),
    [params, setParams] = useState<Record<string, string>>({}),
    [key, setKey] = useState(""),
    [result, setResult] = useState(""),
    [busy, setBusy] = useState(false),
    apps = useQuery(["apps", "packages"], () => request("/api/apps")).data
      ?.packages as any[] | undefined;
  const run = async (mcp = false) => {
    setBusy(true);
    setResult("");
    const start = performance.now();
    try {
      const transport = key
        ? createStudioRequest(key, workspace, locale)
        : request;
      const value = mcp
        ? await transport(
            "/mcp",
            { jsonrpc: "2.0", id: 1, method: "tools/list" },
            "POST",
          )
        : await transport(routePath(selected, params), undefined, "GET");
      setResult(
        `${milliseconds(performance.now() - start)}\n${JSON.stringify(value, null, 2)}`,
      );
    } catch (e) {
      setResult((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <h2>{t("routes")}</h2>
      <p>{t("readOnly")}</p>
      <p>
        {t("scope")}: <code>{workspace}</code>
      </p>
      <Field label={t("search")}>
        <TextInput
          type="search"
          name="veyndo-api-route-filter"
          autoComplete="off"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
      </Field>
      <div className="api-explorer-grid">
        <div className="api-route-list">
          {routes
            .filter((r) =>
              `${r.method} ${r.path}`
                .toLowerCase()
                .includes(search.toLowerCase()),
            )
            .map((r) => (
              <button
                type="button"
                className="api-route"
                aria-label={`${r.method} ${r.path}`}
                key={r.key}
                aria-pressed={r === selected}
                onClick={() => {
                  setSelected(r);
                  setParams({});
                  setResult("");
                }}
              >
                <Badge>{r.method}</Badge>
                <code>{r.path}</code>
              </button>
            ))}
        </div>
        <div>
          <h3>
            <Badge>{selected.method}</Badge> <code>{selected.path}</code>
          </h3>
          <small>{selected.source}</small>
          {Array.from(selected.path.matchAll(/\{([^}]+)\}/g), (m) => m[1]).map(
            (param) => (
              <label key={param}>
                {param}
                <input
                  required
                  value={params[param] ?? ""}
                  onChange={(e) =>
                    setParams({ ...params, [param]: e.target.value })
                  }
                />
              </label>
            ),
          )}
          <Field label={t("key")}>
            <TextInput
              type="password"
              name="veyndo-api-test-credential"
              autoComplete="new-password"
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
          </Field>
          <div className="workbench-row">
            <Button
              tone="primary"
              type="submit"
              disabled={busy || !reads(selected)}
              onClick={() => void run()}
            >
              {t(busy ? "testing" : "test")}
            </Button>
            <Button
              type="submit"
              disabled={busy}
              onClick={() => void run(true)}
            >
              {t("protocol")}
            </Button>
          </div>
          {!!result && (
            <>
              <h3>{t("result")}</h3>
              <pre className="api-response" role="status">
                {result}
              </pre>
            </>
          )}
        </div>
      </div>
      <details>
        <summary>{t("apps")}</summary>
        {(apps ?? []).map((p) => (
          <article key={p.id}>
            <strong>{p.id}</strong>
            <pre>{JSON.stringify(p.manifest.apiRoutes ?? [], null, 2)}</pre>
          </article>
        ))}
      </details>
    </Card>
  );
}
