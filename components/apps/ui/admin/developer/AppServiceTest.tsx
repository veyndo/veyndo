/** Calls one service action of the version installed in a sandbox; only the operator's sandbox service can answer. */
import { useEffect, useRef, useState } from "react";
import {
  Button,
  Field,
  Notice,
  Select,
  Stack,
  TextArea,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useAppServiceText } from "../../../../../frontend/src/shared/i18n/app-service-i18n";
import type { Build } from "./useAppStudio";
import { parsedInput, sampleInput } from "./service-input";
/** A refused call: the translated reason and the exact text of the server. */
type Refusal = Error & { diagnostic?: string };
export default function AppServiceTest({
  build,
  request,
}: {
  build: Build;
  /** A request bound to the sandbox the build is installed in. */
  request: RequestFn;
}) {
  const s = useAppServiceText(),
    actions = (build.manifest.actions ?? []).filter(
      (action) => action.handler === "service",
    );
  const [name, setName] = useState(actions[0]?.name ?? ""),
    [texts, setTexts] = useState<Record<string, string>>({}),
    [busy, setBusy] = useState(false),
    [outcome, setOutcome] = useState<{ answer?: unknown; error?: Refusal }>({});
  const action = actions.find((a) => a.name === name) ?? actions[0];
  // An answer belongs to the version and sandbox it was asked in.
  const asked = useRef(0);
  useEffect(() => {
    asked.current++;
    setOutcome({});
    setBusy(false);
  }, [build.digest, request]);
  if (!action) return null;
  const text =
    texts[action.name] ??
    JSON.stringify(sampleInput(action.inputSchema), null, 2);
  const input = parsedInput(text);
  const call = async () => {
    if (!input) return;
    const current = ++asked.current;
    setBusy(true);
    setOutcome({});
    try {
      const answer = await request(
        `/api/apps/${build.app}/actions/${action.name}`,
        input.value,
      );
      if (current === asked.current) setOutcome({ answer });
    } catch (e) {
      if (current === asked.current) setOutcome({ error: e as Refusal });
    } finally {
      if (current === asked.current) setBusy(false);
    }
  };
  return (
    <Stack gap="4">
      <p>{s("boundary")}</p>
      <Field label={s("action")}>
        <Select
          value={action.name}
          onChange={(e) => {
            setName(e.target.value);
            setOutcome({});
          }}
        >
          {actions.map((a) => (
            <option key={a.name} value={a.name}>
              {a.name}
            </option>
          ))}
        </Select>
      </Field>
      <Field label={s("input")} error={input ? undefined : s("notJson")}>
        <TextArea
          rows={6}
          spellCheck={false}
          value={text}
          onChange={(e) => {
            setTexts({ ...texts, [action.name]: e.target.value });
            setOutcome({});
          }}
        />
      </Field>
      <Stack direction="row" align="center" wrap>
        <Button
          type="button"
          tone="primary"
          disabled={busy || !input}
          onClick={() => void call()}
        >
          {s(busy ? "calling" : "call")}
        </Button>
      </Stack>
      {outcome.error && (
        <Notice tone="danger">
          <p>{outcome.error.message}</p>
          {outcome.error.diagnostic &&
            outcome.error.diagnostic !== outcome.error.message && (
              <code>{outcome.error.diagnostic}</code>
            )}
        </Notice>
      )}
      {outcome.answer !== undefined && (
        <div role="status">
          <strong>{s("answer")}</strong>
          <pre>{JSON.stringify(outcome.answer, null, 2)}</pre>
        </div>
      )}
    </Stack>
  );
}
