/** Proposed versions run in the existing actor-private native preview, or against the sandbox service of the app; diagnostic repair returns to the same composer. */
import { Button } from "../../../../../frontend/src/kit/ui";
import { useMemo, useState } from "react";
import type { Build } from "./useAppStudio";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useAppPreview } from "./useAppPreview";
import { useBuildingText } from "../../../../../frontend/src/shared/i18n/app-building-i18n";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import AppServiceStatus from "./AppServiceStatus";
import AppServiceTest from "./AppServiceTest";
import { useAppServiceText } from "../../../../../frontend/src/shared/i18n/app-service-i18n";
import SandboxPreview from "./SandboxPreview";
export default function AppProposalTest({
  build,
  request,
  sandboxRequest,
  onRepair,
  onStage,
}: {
  build: Build;
  /** Installs a proposal with its own service in the selected sandbox. */
  onStage: () => void;
  request: RequestFn;
  sandboxRequest: (environment: string) => RequestFn;
  onRepair: (prompt: string) => void;
}) {
  const preview = useAppPreview(build.manifest, request),
    t = useBuildingText(),
    { locale } = useLocale();
  const [selected, setSelected] = useState(
    build.manifest.surfaces?.[0]?.id ?? "",
  );
  const scoped = useMemo(
    () => sandboxRequest(preview.result?.environment ?? build.environment),
    [sandboxRequest, preview.result?.environment, build.environment],
  );
  const s = useAppServiceText();
  if (build.service)
    return (
      <section className="app-model-card">
        <AppServiceStatus service={build.service} />
        {build.service.sandbox.approved &&
          (build.state === "staged" ? (
            <AppServiceTest build={build} request={scoped} />
          ) : (
            <Button type="button" onClick={onStage}>
              {s("install")}
            </Button>
          ))}
      </section>
    );
  return (
    <section className="app-model-card">
      <Button
        type="button"
        disabled={preview.busy}
        onClick={() => void preview.run()}
      >
        {t("testProposal")}
      </Button>
      {preview.error && (
        <div role="alert">
          <p>{preview.error}</p>
          <button
            type="button"
            onClick={() =>
              onRepair(`${t("validationPrompt")}\n${preview.error}`)
            }
          >
            {t("validationIdea")}
          </button>
        </div>
      )}
      {preview.active && preview.result && (
        <>
          <select
            aria-label={t("surfaces")}
            value={selected}
            onChange={(e) => setSelected(e.target.value)}
          >
            {build.manifest.surfaces?.map((s) => (
              <option key={s.id} value={s.id}>
                {contentText(s.label, locale, "en-GB") || s.id}
              </option>
            ))}
          </select>
          <SandboxPreview
            key={`${preview.result.digest}:${selected}`}
            app={build.app}
            version={build.version}
            view={selected}
            request={scoped}
          />
        </>
      )}
    </section>
  );
}
