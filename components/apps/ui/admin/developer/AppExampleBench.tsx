/** Test bench of an app: edits its situations and runs them in the real isolated module, without saving a version. */
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { useAppBenchText } from "../../../../../frontend/src/shared/i18n/app-bench-i18n";
import AppCommerceExamples from "./AppCommerceExamples";
import AppConfigurationExamples from "./AppConfigurationExamples";
import AppPriceRules from "./AppPriceRules";
import type {
  CommerceResult,
  ConfigurationResult,
  PriceResult,
} from "./app-examples";
import { useExampleRun } from "./useExampleRun";
export default function AppExampleBench({
  manifest,
  onChange,
  request,
}: {
  manifest: Manifest;
  onChange: (m: Manifest) => void;
  request?: RequestFn;
}) {
  const b = useAppBenchText(),
    bench = useExampleRun(manifest, request);
  const count =
    (manifest.capability?.examples.length ?? 0) +
    (manifest.configuration?.inputs?.examples?.length ?? 0) +
    (manifest.priceRules ?? []).flatMap((rule) => rule.examples).length;
  const failed = bench.report?.examples.filter((r) => !r.passed).length ?? 0;
  return (
    <Stack gap="4">
      <p>{b("synthetic")}</p>
      {request && count > 0 && (
        <Stack direction="row" align="center" wrap>
          <Button
            type="button"
            tone="primary"
            disabled={bench.busy}
            onClick={() => void bench.run()}
          >
            {b(bench.busy ? "running" : "run")}
          </Button>
        </Stack>
      )}
      {bench.error && (
        <Notice tone="danger">
          {bench.error.source ? (
            <>
              <p>{b("sourceFails")}</p>
              <pre>{bench.error.source}</pre>
            </>
          ) : (
            bench.error.message
          )}
        </Notice>
      )}
      {bench.outdated && !bench.busy && <Notice>{b("outdated")}</Notice>}
      {bench.report && (
        <Notice tone={failed ? "danger" : "positive"}>
          {failed
            ? b("someFailed")
                .replace("{count}", String(failed))
                .replace("{total}", String(bench.report.examples.length))
            : b("allPassed")}
        </Notice>
      )}
      <AppCommerceExamples
        manifest={manifest}
        onChange={onChange}
        results={bench.report?.examples.filter(
          (r): r is CommerceResult => r.kind === "commerce",
        )}
      />
      <AppConfigurationExamples
        manifest={manifest}
        onChange={onChange}
        results={bench.report?.examples.filter(
          (r): r is ConfigurationResult => r.kind === "configuration",
        )}
      />
      <AppPriceRules
        rules={manifest.priceRules}
        results={bench.report?.examples.filter(
          (r): r is PriceResult => r.kind === "price",
        )}
      />
    </Stack>
  );
}
