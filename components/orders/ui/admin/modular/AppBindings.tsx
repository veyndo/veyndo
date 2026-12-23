/** The installed apps a merchant makes part of a business model on purpose. An app that is not chosen here never appears in its plan. */
import { Checkbox, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { usePlanText } from "./plan-i18n";
import "./modular.css";

type Installed = {
  id: string;
  version: string;
  active: boolean;
  manifest?: { name?: Record<string, string> };
};

export default function AppBindings({
  request,
  bound,
  onBound,
}: {
  request: RequestFn;
  bound: string[];
  onBound: (apps: string[]) => void;
}) {
  const { p, locale } = usePlanText();
  const read = useRead<{ packages?: Installed[]; mainLocale?: string }>(
    request,
    "/api/apps",
  );
  const packages = read.data?.packages ?? [];
  const name = (app: Installed) =>
    `${contentText(app.manifest?.name ?? {}, locale, read.data?.mainLocale ?? "en-GB") || app.id} ${app.version}`;
  return (
    <fieldset className="model-group">
      <legend>{p("bindApps")}</legend>
      <p>{p("bindAppsHint")}</p>
      {!!read.error && <Notice tone="warning">{p("appsUnread")}</Notice>}
      {read.data && !packages.length && <p>{p("noApps")}</p>}
      <Stack gap="2">
        {packages.map((app) => (
          <Checkbox
            key={app.id}
            disabled={!app.active}
            checked={bound.includes(app.id)}
            label={
              app.active ? name(app) : p("inactiveApp", { app: name(app) })
            }
            onChange={(event) =>
              onBound(
                event.target.checked
                  ? [...bound, app.id]
                  : bound.filter((id) => id !== app.id),
              )
            }
          />
        ))}
      </Stack>
    </fieldset>
  );
}
