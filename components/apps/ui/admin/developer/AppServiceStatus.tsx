/** What the operator prepared for the service of one app version: sandbox and live endpoint, and the fingerprint to approve. */
import { Badge, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { useAppServiceText } from "../../../../../frontend/src/shared/i18n/app-service-i18n";
import type { ServiceReport } from "./useAppStudio";
export default function AppServiceStatus({
  service,
}: {
  service: ServiceReport;
}) {
  const s = useAppServiceText();
  return (
    <Stack gap="2">
      <strong>{s("service")}</strong>
      {(["sandbox", "live"] as const).map((side) => {
        const { configured, approved } = service[side];
        return (
          <span key={side}>
            {s(side)}{" "}
            <Badge
              tone={approved ? "positive" : configured ? "warning" : "neutral"}
            >
              {s(approved ? "ready" : configured ? "unapproved" : "missing")}
            </Badge>
          </span>
        );
      })}
      {!service.sandbox.configured && <Notice>{s("noSandbox")}</Notice>}
      {!(service.sandbox.approved && service.live.approved) && (
        <span>
          {s("fingerprint")} <code>{service.digest}</code>
        </span>
      )}
    </Stack>
  );
}
