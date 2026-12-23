/** Where an installed app came from when another shop of this installation offered it, and whether that offer was withdrawn. */
import { Notice } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { Sharing } from "../developer/sharing/sharing-model";
import { useSharingText } from "../developer/sharing/sharing-i18n";

export default function AppSharedOrigin({
  app,
  version,
  request,
}: {
  app: string;
  version: string;
  request: RequestFn;
}) {
  const { t } = useSharingText();
  const read = useRead<Sharing>(request, "/api/shared-capabilities");
  // A note beside the app: without a readable answer the page stays as it is.
  const taken = read.data?.taken?.find(
    (one) => one.kind === "app" && one.name === app && one.version === version,
  );
  if (!taken) return null;
  return (
    <Notice tone={taken.withdrawn ? "warning" : "neutral"}>
      <p>
        {t("origin", {
          publisher: taken.publisher,
          version: taken.version,
          license: taken.license,
        })}
      </p>
      {taken.withdrawn && <p>{t("withdrawnNotice")}</p>}
    </Notice>
  );
}
