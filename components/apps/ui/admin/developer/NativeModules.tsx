/** Native Rust modules of the running server: contract, contract test, a coding task and what came back. Nothing here installs a module. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Stack,
  TextArea,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import AgentTaskTransfer from "../../../../../frontend/src/shared/agents/AgentTaskTransfer";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useNativeModulesText } from "./native-modules-i18n";
import {
  handedIn,
  type ContractTest,
  type NativeModule,
  type NativeModules as Answer,
} from "./native-modules-model";

function Module({
  module,
  request,
  mayManage,
  onHandedIn,
}: {
  module: NativeModule;
  request: RequestFn;
  mayManage: boolean;
  onHandedIn: () => Promise<unknown>;
}) {
  const { t, check } = useNativeModulesText(),
    { locale } = useLocale();
  const [contract, setContract] = useState<unknown>(),
    [test, setTest] = useState<ContractTest>(),
    [prompt, setPrompt] = useState(""),
    [task, setTask] = useState<unknown>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const path = `/api/developer/modules/${module.name}` as const;
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const wrong = test?.observed.filter((o) => !o.passed) ?? [];
  const title = module.title?.[locale.slice(0, 2)] ?? module.title?.en;
  return (
    <details>
      <Stack as="summary" direction="row" align="center" gap="2" wrap>
        <code>{module.name}</code>
        <small>{module.version}</small>
        {title && <span>{title}</span>}
      </Stack>
      <Stack gap="4">
        {error && <Notice tone="danger">{error}</Notice>}
        <Stack direction="row" gap="2" wrap>
          <Button
            type="button"
            disabled={busy}
            onClick={() =>
              void run(async () => setContract(await request(path)))
            }
          >
            {t("contract")}
          </Button>
          <Button
            type="button"
            disabled={busy}
            onClick={() =>
              void run(async () => setTest(await request(`${path}/test`, {})))
            }
          >
            {t("test")}
          </Button>
        </Stack>
        {contract !== undefined && (
          <pre>{JSON.stringify(contract, null, 2)}</pre>
        )}
        {test && (
          <Notice tone={test.passed ? "positive" : "danger"}>
            {test.passed
              ? t("passed", { count: test.observed.length })
              : t("failed", { count: wrong.length })}{" "}
            {test.notObserved.length > 0 &&
              t("notObserved", { count: test.notObserved.length })}
            {wrong.length > 0 && (
              <ul>
                {wrong.map((o) => (
                  <li key={`${o.check}:${o.subject}`}>
                    {check(o.check)} <code>{o.subject}</code> {o.detail}
                  </li>
                ))}
              </ul>
            )}
          </Notice>
        )}
        {mayManage && (
          <>
            <Field label={t("prompt")}>
              <TextArea
                rows={3}
                maxLength={8000}
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
              />
            </Field>
            <Stack direction="row">
              <Button
                type="button"
                disabled={busy || !prompt.trim()}
                onClick={() =>
                  void run(async () =>
                    setTask(await request(`${path}/task`, { prompt })),
                  )
                }
              >
                {t("task")}
              </Button>
            </Stack>
            <AgentTaskTransfer
              task={task}
              name={`${module.name}-module-task.json`}
              busy={busy}
              onImport={async (value) => {
                await request(
                  "/api/developer/modules",
                  handedIn(module.name, value),
                );
                await onHandedIn();
              }}
            />
          </>
        )}
      </Stack>
    </details>
  );
}

export default function NativeModules({
  request,
  mayManage,
}: {
  request: RequestFn;
  mayManage: boolean;
}) {
  const { t, state } = useNativeModulesText();
  const read = useRead<Answer>(request, "/api/developer/modules");
  if (read.error)
    return <Notice tone="danger">{(read.error as Error).message}</Notice>;
  if (!read.data) return null;
  const { modules, descriptors } = read.data;
  return (
    <div className="studio-page api-console">
      <Card title={t("title", { count: modules.length })} level={2}>
        <p>{t("hint")}</p>
        <Stack gap="4">
          {modules.map((module) => (
            <Module
              key={module.name}
              module={module}
              request={request}
              mayManage={mayManage}
              onHandedIn={read.refetch}
            />
          ))}
        </Stack>
      </Card>
      {descriptors.length > 0 && (
        <Card title={t("descriptors")} level={2}>
          <p>{t("descriptorsHint")}</p>
          <Stack as="ul" gap="2">
            {descriptors.map((d) => (
              <Stack
                as="li"
                key={`${d.module}:${d.sourceHash}`}
                direction="row"
                align="center"
                gap="2"
                wrap
              >
                <code>{d.module}</code>
                <Badge tone={d.state === "installed" ? "positive" : "warning"}>
                  {state(d.state)}
                </Badge>
                <code>{d.sourceHash.slice(0, 12)}</code>
              </Stack>
            ))}
          </Stack>
        </Card>
      )}
    </div>
  );
}
