/** Collapsed automatic rule checks of an app: the test bench, or how to begin when the app decides nothing yet. */
import { Button } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { useAppCapabilityText } from "../../../../../frontend/src/shared/i18n/app-capability-i18n";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import AppExampleBench from "./AppExampleBench";
export default function AppCapabilityChecks({
  manifest,
  onChange,
  onAssist,
  request,
}: {
  manifest: Manifest;
  onChange: (m: Manifest) => void;
  onAssist?: (prompt: string) => void;
  request?: RequestFn;
}) {
  const t = useAppCapabilityText();
  const count =
    (manifest.capability?.examples.length ?? 0) +
    (manifest.configuration?.inputs?.examples?.length ?? 0);
  const decides = !!manifest.commerceHooks || !!manifest.configuration?.inputs;
  return (
    <details className="app-capability-checks">
      <summary>
        <Icon name="check" size={18} />
        <span>{t("testsOptional")}</span>
        <span className="studio-badge">{count}</span>
      </summary>
      {count ? (
        <p>{t("testSummary").replace("{count}", String(count))}</p>
      ) : (
        <p>{t("noTestsHelp")}</p>
      )}
      {(decides || count > 0) && (
        <AppExampleBench
          manifest={manifest}
          onChange={onChange}
          request={request}
        />
      )}
      {onAssist && (
        <Button type="button" onClick={() => onAssist(t("testsRequest"))}>
          <Icon name="spark" size={16} />
          {t("prepareTests")}
        </Button>
      )}
    </details>
  );
}
