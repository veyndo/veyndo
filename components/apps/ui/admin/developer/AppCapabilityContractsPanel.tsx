/** Visual App Studio bridge panel reading live tenant capability contracts and projecting selected contracts into draft Manifest actions. */
import { useState } from "react";
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type {
  Action,
  Manifest,
} from "../../../../../frontend/src/shared/apps/native/types";
import { useAppCapabilityText } from "../../../../../frontend/src/shared/i18n/app-capability-i18n";
import Icon from "../../../../../frontend/src/shared/ui/Icon";

type ContractSummary = {
  id: string;
  version: string;
  providerId: string;
  runtime: string;
  ring: string;
  function: string;
  [key: string]: unknown;
};

type ManifestReport = {
  appId: string;
  version: string;
  runtime: string;
  substrate?: string;
  ring: string;
  active: boolean;
  contracts: ContractSummary[];
  unmappedGaps: string[];
};

type InventoryReport = {
  apps: ManifestReport[];
  duplicateCapabilities: Record<string, string[]>;
  totalContracts: number;
  totalGaps: number;
};

export default function AppCapabilityContractsPanel({
  manifest,
  request,
  onAddAction,
}: {
  manifest: Manifest;
  request: RequestFn;
  onAddAction: (action: Action) => void;
}) {
  const t = useAppCapabilityText();
  const [inventory, setInventory] = useState<InventoryReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");

  async function loadInventory() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const data = (await request(
        "/api/apps/capability-inventory",
      )) as InventoryReport;
      setInventory(data);
    } catch (err) {
      setInventory(null);
      setError(
        t("contractsFailed").replace(
          "{error}",
          err instanceof Error ? err.message : String(err),
        ),
      );
    } finally {
      setBusy(false);
    }
  }

  async function projectContract(contract: ContractSummary) {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const actionName = contract.id.split(".").pop() ?? "";
      const existingAction = (manifest.actions ?? []).find(
        (a) => a.name === actionName,
      );
      if (existingAction) {
        const res = (await request(
          "/api/apps/capability-contracts/merge-action",
          { contract, existingAction },
        )) as { action?: Action; preservedFields?: string[] };
        if (!res?.action) {
          throw new Error(contract.id);
        }
        onAddAction(res.action);
        setStatus(
          t("contractsActionMerged")
            .replace("{name}", res.action.name)
            .replace("{count}", String(res.preservedFields?.length ?? 0)),
        );
        return;
      }
      const res = (await request(
        "/api/apps/capability-contracts/to-manifest-action",
        contract,
      )) as { action?: Action };
      if (!res?.action) {
        throw new Error(contract.id);
      }
      onAddAction(res.action);
      setStatus(t("contractsActionAdded").replace("{name}", res.action.name));
    } catch (err) {
      setError(
        t("contractsFailed").replace(
          "{error}",
          err instanceof Error ? err.message : String(err),
        ),
      );
    } finally {
      setBusy(false);
    }
  }

  const duplicates = inventory
    ? Object.entries(inventory.duplicateCapabilities ?? {})
    : [];
  const matchingApps = inventory
    ? inventory.apps.filter((app) => app.appId === manifest.id)
    : [];
  const visibleApps =
    matchingApps.length > 0 ? matchingApps : (inventory?.apps ?? []);

  return (
    <details className="app-capability-checks">
      <summary>
        <Icon name="box" size={18} />
        <span>{t("contractsTitle")}</span>
        <span className="studio-badge">{inventory?.totalContracts ?? 0}</span>
      </summary>
      <div className="app-intent-actions">
        <Button
          type="button"
          disabled={busy}
          onClick={() => void loadInventory()}
        >
          {busy ? t("contractsLoading") : t("contractsLoad")}
        </Button>
      </div>
      {error && <Notice tone="danger">{error}</Notice>}
      {status && <Notice tone="neutral">{status}</Notice>}
      {inventory && (
        <>
          <p>
            {t("contractsSummary")
              .replace("{apps}", String(inventory.apps.length))
              .replace("{contracts}", String(inventory.totalContracts))
              .replace("{gaps}", String(inventory.totalGaps))}
          </p>
          {duplicates.length > 0 && (
            <Notice tone="warning">
              {t("contractsDuplicates").replace(
                "{items}",
                duplicates
                  .map(([id, owners]) => `${id} (${owners.join(", ")})`)
                  .join("; "),
              )}
            </Notice>
          )}
          {visibleApps.length === 0 ? (
            <p>{t("contractsEmpty")}</p>
          ) : (
            <div className="app-capability-examples">
              {visibleApps.map((app) => (
                <article key={app.appId}>
                  <small>
                    {app.appId}@{app.version} · {app.substrate ?? app.runtime}
                  </small>
                  <span className="studio-badge">
                    {t(app.active ? "contractsActive" : "contractsInactive")}
                  </span>
                  {app.unmappedGaps.length > 0 && (
                    <p>
                      {t("contractsGaps").replace(
                        "{items}",
                        app.unmappedGaps.join(", "),
                      )}
                    </p>
                  )}
                  {app.contracts.map((contract) => (
                    <div key={contract.id}>
                      <strong>{contract.id}</strong>
                      <p>{contract.function}</p>
                      <Button
                        type="button"
                        disabled={busy}
                        onClick={() => void projectContract(contract)}
                      >
                        {t("contractsAddAction")}
                      </Button>
                    </div>
                  ))}
                </article>
              ))}
            </div>
          )}
        </>
      )}
    </details>
  );
}
