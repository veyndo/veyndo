/** Menu and injection sites are the existing surfaces, with explicit action allowlists and live role scopes. */
import {
  Button,
  Checkbox,
  Field,
  Select,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type {
  Manifest,
  Surface,
} from "../../../../../frontend/src/shared/apps/native/types";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import { useAppStudioText } from "../../../../../frontend/src/shared/i18n/app-studio-i18n";
import { useAssistantText } from "../../../../../frontend/src/shared/i18n/app-assistant-i18n";
import { locations, textMap } from "./app-model";
import { placements } from "./assistant-model";
import { appScopes } from "./AppActionAccess";
export default function AppMenuEditor({
  manifest,
  onChange,
}: {
  manifest: Manifest;
  onChange: (m: Manifest) => void;
}) {
  const { a } = useAppStudioText(),
    { t } = useAssistantText();
  const surfaces = manifest.surfaces ?? [];
  const patch = (id: string, p: Partial<Surface>) =>
    onChange({
      ...manifest,
      surfaces: surfaces.map((s) => (s.id === id ? { ...s, ...p } : s)),
    });
  return (
    <Stack as="section" gap="4" className="app-model-card">
      <h2>{a("menuEditor")}</h2>
      <p>{a("menuHint")}</p>
      {surfaces.map((s) => (
        <Stack as="article" gap="4" className="app-model-card" key={s.id}>
          <header>
            <code>{s.id}</code>
            <Button
              type="button"
              onClick={() =>
                onChange({
                  ...manifest,
                  surfaces: surfaces.filter((x) => x.id !== s.id),
                })
              }
            >
              {a("delete")}
            </Button>
          </header>
          <LocalizedField
            label={a("title")}
            value={s.label}
            onChange={(v) => patch(s.id, { label: textMap(v) })}
            required
            maxLength={100}
          />
          <Field label={a("location")}>
            <Select
              value={s.location}
              onChange={(e) => patch(s.id, { location: e.target.value })}
            >
              {Object.keys({ ...locations, ...placements }).map((l) => (
                <option key={l} value={l}>
                  {placements[l] ? t(placements[l]) : a(locations[l])}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={a("design")}>
            <Select
              value={s.uiPath}
              onChange={(e) => patch(s.id, { uiPath: e.target.value })}
            >
              {!manifest.views?.some((v) => s.uiPath === `native/${v.id}`) && (
                <option value={s.uiPath}>{s.uiPath}</option>
              )}
              {manifest.views?.map((v) => (
                <option key={v.id} value={"native/" + v.id}>
                  {v.id}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={a("surfacePermission")}>
            <Select
              value={s.permission ?? ""}
              onChange={(e) =>
                patch(s.id, { permission: e.target.value || undefined })
              }
            >
              <option value="">—</option>
              {appScopes.map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
            </Select>
          </Field>
          <div className="app-tool-grid">
            {manifest.actions?.map((x) => (
              <Checkbox
                key={x.name}
                label={<code>{x.name}</code>}
                checked={s.actions.includes(x.name)}
                onChange={(e) =>
                  patch(s.id, {
                    actions: e.target.checked
                      ? [...s.actions, x.name]
                      : s.actions.filter((n) => n !== x.name),
                  })
                }
              />
            ))}
          </div>
        </Stack>
      ))}
      <Stack direction="row">
        <Button
          type="button"
          disabled={!manifest.views?.length || surfaces.length >= 12}
          onClick={() => {
            const id =
              "surface_" + crypto.randomUUID().replaceAll("-", "").slice(0, 12);
            onChange({
              ...manifest,
              surfaces: [
                ...surfaces,
                {
                  id,
                  location: "admin.navigation",
                  label: manifest.name,
                  uiPath: "native/" + manifest.views![0].id,
                  actions: [],
                },
              ],
            });
          }}
        >
          {a("addMenu")}
        </Button>
      </Stack>
    </Stack>
  );
}
