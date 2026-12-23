/** Private environment creation and digest-bound selective release. */
import type { ApiPath } from "../../../../../frontend/src/kit/api";
import {
  useInvalidateRead,
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import {
  Button,
  Card,
  Field,
  LinkButton,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import ReleaseScenarios from "./ReleaseScenarios";
import ReleaseChange from "./ReleaseChange";
import BusinessPackages from "./package/BusinessPackages";
import ReleaseHistory, { type PastRelease } from "./ReleaseHistory";
import type { Change } from "./release-units";
import {
  decisions,
  given,
  type Accepted,
} from "../../../../../frontend/src/shared/merge/merge";
import { useReleaseText } from "./release-units-i18n";
import { useUnitNames } from "./useUnitNames";
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
export type Environment = { id: string; name: string };
export default function EnvironmentManager({
  request,
  environments,
  onRefresh,
  role,
  rights,
  onSelect,
  initialId,
  sandboxRequest,
  onTest,
}: {
  request: RequestFn;
  environments: Environment[];
  onRefresh: () => Promise<void>;
  role: string;
  rights?: string[];
  onSelect: (id: string) => void;
  initialId?: string;
  sandboxRequest?: (environment: string) => RequestFn;
  onTest?: (
    environment: string,
    channel: string,
    scenario?: string,
  ) => void | Promise<void>;
}) {
  const { w } = useWorkbenchText();
  const { r, number } = useReleaseText();
  const [name, setName] = useState("");
  const [id, setId] = useState(
    environments.some((e) => e.id === initialId)
      ? initialId!
      : (environments[0]?.id ?? ""),
  );
  const [selected, setSelected] = useState<string[]>([]);
  /** The places a change takes from the sandbox although the live shop changed them too. */
  const [accepted, setAccepted] = useState<Accepted>({});
  const [actionError, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(false);
  const scope = useMemo(() => ({}), [request, id]);
  const comparison = useRef<HTMLDivElement>(null);
  const currentScope = useRef(scope);
  currentScope.current = scope;
  const diffPath: ApiPath | null = id ? `/api/environments/${id}/diff` : null;
  const releases = useRead(request, "/api/environments");
  const diff = useRead(request, diffPath);
  const setRead = useSetRead(request);
  const invalidate = useInvalidateRead(request);
  const history: PastRelease[] = releases.data?.releases ?? [];
  const changes: Change[] = diff.data?.changes ?? [];
  const limit: number = diff.data?.limit ?? Infinity;
  const names = useUnitNames(diff.data?.mainLocale ?? "");
  const nameOf = (key: string) =>
    names.full(key, changes.find((one) => one.key === key)?.after);
  const loaded = !!diff.data;
  const visibleChanges = changes;
  const visibleSelected = selected;
  // A new comparison clears the selection and what was chosen in it.
  useEffect(() => {
    setSelected([]);
    setAccepted({});
  }, [diff.data]);
  const error =
    actionError ||
    (releases.error as Error | undefined)?.message ||
    (diff.error as Error | undefined)?.message ||
    "";
  const manage = rights
    ? rights.includes("environments.manage")
    : ["owner", "admin"].includes(role);
  const load = async () => {
    const data = await request("/api/environments");
    if (currentScope.current !== scope) return;
    setRead("/api/environments", data);
    if (diffPath) {
      const next = await request(diffPath);
      if (currentScope.current !== scope) return;
      setRead(diffPath, next);
    }
  };
  useEffect(() => {
    setError("");
    setNotice(false);
    setBusy(false);
  }, [request, id, scope]);
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    setNotice(false);
    try {
      await fn();
    } catch (e) {
      if (currentScope.current === scope) setError((e as Error).message);
    } finally {
      if (currentScope.current === scope) setBusy(false);
    }
  };
  /** Opens the changes of a sandbox another part of the page just wrote to. */
  const show = (environment: string) => {
    invalidate(`/api/environments/${environment}/diff`);
    setId(environment);
    comparison.current?.scrollIntoView?.({ block: "start" });
  };
  return (
    <div className="studio-page workbench">
      <div className="page-intro">
        <h1>{w("environments")}</h1>
        <p>{w("stageHint")}</p>
      </div>
      <Card>
        <Stack gap="4">
          <form
            className="workbench-row"
            onSubmit={(e) => {
              e.preventDefault();
              void run(async () => {
                const env = await request("/api/environments", { name });
                await onRefresh();
                if (currentScope.current !== scope) return;
                setId(env.id);
                setName("");
              });
            }}
          >
            <Field label={w("stageName")}>
              <TextInput
                required
                maxLength={80}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </Field>
            <Button tone="primary" type="submit" disabled={busy || !manage}>
              {w("newStage")}
            </Button>
          </form>
          <p className="muted">{w("exclusion")}</p>
        </Stack>
      </Card>
      {environments.length > 0 && (
        <div ref={comparison}>
          <Card>
            <div className="workbench-row">
              <Field label={w("stage")}>
                <Select value={id} onChange={(e) => setId(e.target.value)}>
                  <option value="">{w("chooseStage")}</option>
                  {environments.map((e) => (
                    <option key={e.id} value={e.id}>
                      {e.name}
                    </option>
                  ))}
                </Select>
              </Field>
              <Button type="submit" disabled={!id} onClick={() => onSelect(id)}>
                {w("stage")}
              </Button>
              <LinkButton
                target="_blank"
                rel="noreferrer"
                href={`/?shop=${id}&sandbox=1#`}
              >
                {w("preview")} ↗
              </LinkButton>
              <Button
                type="submit"
                disabled={busy || !id}
                onClick={() => void run(load)}
              >
                {w("changes")}
              </Button>
            </div>
            {id && sandboxRequest && onTest && (
              <ReleaseScenarios
                environment={id}
                scope={scope}
                rights={rights ?? []}
                sandboxRequest={sandboxRequest}
                onOpen={onTest}
              />
            )}
            {loaded && !visibleChanges.length && <p>{w("noChanges")}</p>}
            <Stack gap="4">
              {visibleChanges.length > 1 && (
                <Stack direction="row">
                  <Button
                    type="button"
                    disabled={busy || !manage}
                    onClick={() =>
                      setSelected(
                        visibleChanges
                          // A place both shops changed is looked at on its own.
                          .filter((c) =>
                            c.merge ? !c.merge.open : !c.conflict,
                          )
                          .map((c) => c.key),
                      )
                    }
                  >
                    {r("selectAll")}
                  </Button>
                </Stack>
              )}
              <div>
                {visibleChanges.map((c) => {
                  const chosen = visibleSelected.includes(c.key);
                  const missing = chosen
                    ? (c.needs ?? []).filter(
                        (key) => !visibleSelected.includes(key),
                      )
                    : [];
                  return (
                    <ReleaseChange
                      key={c.key}
                      change={c}
                      names={names}
                      shop={diff.data ?? {}}
                      selected={chosen}
                      missing={missing.map(nameOf)}
                      accept={accepted[c.key] ?? []}
                      onChoose={(pointers, sandbox) =>
                        setAccepted((all) =>
                          given(all, c.key, pointers, sandbox),
                        )
                      }
                      disabled={busy || !manage}
                      onSelect={(on) =>
                        setSelected(
                          on
                            ? [...selected, c.key]
                            : selected.filter((key) => key !== c.key),
                        )
                      }
                      onSelectNeeds={() =>
                        setSelected([...selected, ...missing])
                      }
                    />
                  );
                })}
              </div>
            </Stack>
            {visibleSelected.length > limit && (
              <Notice tone="danger">
                {r("limit", { limit: number(limit) })}
              </Notice>
            )}
            <Button
              tone="primary"
              type="submit"
              disabled={
                !visibleSelected.length ||
                visibleSelected.length > limit ||
                busy ||
                !manage
              }
              onClick={() =>
                void run(async () => {
                  await request(`/api/environments/${id}/release`, {
                    approve: true,
                    selections: visibleChanges
                      .filter((c) => visibleSelected.includes(c.key))
                      .map((c) => ({
                        key: c.key,
                        digest: c.digest,
                        live: c.live,
                        ...(c.merge && {
                          decisions: decisions([c.merge], accepted)[
                            c.merge.key
                          ],
                        }),
                      })),
                  });
                  await load();
                  // A released business is one the live shop took over.
                  invalidate("/api/business-packages");
                  if (currentScope.current === scope) setNotice(true);
                })
              }
            >
              {w("release")} · {visibleSelected.length}
            </Button>
          </Card>
        </div>
      )}
      {notice && <p role="status">{w("released")}</p>}
      {error && <Notice tone="danger">{error}</Notice>}
      {sandboxRequest && (
        <BusinessPackages
          request={request}
          sandboxRequest={sandboxRequest}
          environments={environments}
          manage={manage}
          onRefresh={onRefresh}
          onShow={show}
        />
      )}
      <ReleaseHistory
        releases={history}
        request={request}
        manage={manage}
        onTakenBack={async () => {
          // The version of a business that came with the release is the one from before again.
          invalidate("/api/business-packages");
          await load();
        }}
      />
    </div>
  );
}
