/** The readable program of a checkout rule: a person edits it here and the server builds it in the locked container. Only a built program replaces the component, so both always belong together. */
import { useState } from "react";
import {
  Button,
  Field,
  Notice,
  Stack,
  TextArea,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { useHookProgramText } from "./hook-program-i18n";
import { STARTER } from "./hook-program-starter";

type Hooks = NonNullable<Manifest["commerceHooks"]>;
/** What a build gives back: the component, or what its author or the runner has to correct. */
type Built = {
  component: string | null;
  problem: { detail: string } | null;
};
export default function AppHookProgram({
  hooks,
  onBuilt,
  request,
}: {
  hooks: Hooks;
  onBuilt: (hooks: Hooks) => void;
  request: RequestFn;
}) {
  const t = useHookProgramText();
  const [source, setSource] = useState(hooks.program?.source),
    [busy, setBusy] = useState(false),
    [problem, setProblem] = useState("");
  if (source === undefined)
    return (
      <Stack direction="row">
        <Button type="button" onClick={() => setSource(STARTER)}>
          {t("start")}
        </Button>
      </Stack>
    );
  const changed = source !== hooks.program?.source;
  const build = async () => {
    setBusy(true);
    setProblem("");
    try {
      const program = { language: "typescript" as const, source };
      const built: Built = await request("/api/developer/hooks/build", program);
      if (built.component)
        onBuilt({ ...hooks, source: built.component, program });
      else setProblem(built.problem?.detail ?? "");
    } catch (e) {
      setProblem((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Stack gap="4">
      <Field label={t("program")} hint={t("hint")}>
        <TextArea
          className="app-source"
          spellCheck={false}
          rows={18}
          maxLength={12000}
          value={source}
          onChange={(e) => setSource(e.target.value)}
        />
      </Field>
      {problem && (
        <Notice tone="danger" title={t("refused")}>
          <pre>{problem}</pre>
        </Notice>
      )}
      {changed && !problem && <Notice>{t("unbuilt")}</Notice>}
      <Stack direction="row">
        <Button
          type="button"
          tone="primary"
          disabled={busy || !changed || !source.trim()}
          onClick={() => void build()}
        >
          {t(busy ? "building" : "build")}
        </Button>
      </Stack>
    </Stack>
  );
}
