/** The saved choice of business models a shop runs, pinned to published versions; Studio orders its navigation by them. */
import {
  Button,
  Card,
  Checkbox,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type {
  BusinessModelRef,
  Config,
} from "../../../../../frontend/src/shared/api/shop-api";
import { useSettingsDraft } from "../../../../shop/ui/admin/settings/useSettingsDraft";
import type { DynamicModelSummary } from "./DynamicModelWorkspace";
import { useModularText } from "./modular-i18n";
import NotForSale from "./NotForSale";
import "./modular.css";

export default function ActiveBusinessModels({
  request,
  published,
  canWrite,
  onSaved,
}: {
  request: RequestFn;
  published: DynamicModelSummary[];
  canWrite: boolean;
  /** Reads the active models again, so the navigation follows the saved choice. */
  onSaved: () => void;
}) {
  const { m, modelName } = useModularText();
  const { value, dirty, busy, error, saved, change, save, reload } =
    useSettingsDraft<Config>(request, "/api/merchant/commerce");
  const active = value?.data.activeBusinessModels ?? [];
  // Only a model that declares commitments describes a business the shop can run.
  const offered = published.flatMap((model) =>
    model.version &&
    model.offerPlan?.authority === "declared_model" &&
    model.offerPlan.lines?.length
      ? [{ ...model, version: model.version }]
      : [],
  );
  const choose = (next: BusinessModelRef[]) => {
    if (!value) return;
    const { activeBusinessModels: _, ...rest } = value.data;
    // No active model is the absent field, as the server stores it.
    change(next.length ? { ...rest, activeBusinessModels: next } : rest);
  };
  const rows = [
    ...offered.map((model) => ({
      id: model.id,
      version:
        active.find(({ id }) => id === model.id)?.version ?? model.version,
      latest: model.latestVersion ?? model.version,
      name: modelName(model.id, model.title),
      model,
    })),
    ...active
      .filter((model) => !offered.some(({ id }) => id === model.id))
      .map(({ id, version }) => ({
        id,
        version,
        latest: "",
        name: modelName(id),
        model: undefined,
      })),
  ];
  return (
    <Card
      level={2}
      title={m("activeHeading")}
      aria-label={m("activeHeading")}
      className="model-group"
    >
      <p>{m("activeHint")}</p>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button type="button" onClick={() => void reload()}>
              {m("activeReload")}
            </Button>
          }
        >
          {error}
        </Notice>
      )}
      {saved && <Notice tone="positive">{m("activeSaved")}</Notice>}
      {value && (
        <Stack gap="5">
          <Stack gap="3">
            {rows.map((row) => {
              const chosen = active.some((model) => model.id === row.id);
              return (
                <Stack key={row.id} direction="row" align="center" wrap>
                  <Checkbox
                    label={`${row.name} (${row.version})`}
                    checked={chosen}
                    disabled={!canWrite || busy}
                    onChange={(event) =>
                      choose(
                        event.target.checked
                          ? [...active, { id: row.id, version: row.version }]
                          : active.filter((model) => model.id !== row.id),
                      )
                    }
                  />
                  {!row.latest && <span>{m("activeMissing")}</span>}
                  {chosen && row.latest && row.latest !== row.version && (
                    <Button
                      type="button"
                      tone="secondary"
                      disabled={!canWrite || busy}
                      onClick={() =>
                        choose(
                          active.map((model) =>
                            model.id === row.id
                              ? { id: row.id, version: row.latest }
                              : model,
                          ),
                        )
                      }
                    >
                      {m("activeUpgrade", { version: row.latest })}
                    </Button>
                  )}
                  {/* A shop's own offer says it in the list of offers. */}
                  {chosen &&
                    row.model?.source === "builtin" &&
                    row.model.buyable === false &&
                    !!row.model.missing?.length && (
                      <NotForSale
                        missing={row.model.missing}
                        lines={row.model.offerPlan?.lines ?? []}
                        own={false}
                      />
                    )}
                </Stack>
              );
            })}
          </Stack>
          {canWrite ? (
            <Button
              type="button"
              tone="primary"
              style={{ alignSelf: "flex-start" }}
              disabled={busy || !dirty}
              onClick={() => void save().then(onSaved)}
            >
              {m("activeSave")}
            </Button>
          ) : (
            <p>{m("activeReadOnly")}</p>
          )}
        </Stack>
      )}
    </Card>
  );
}
