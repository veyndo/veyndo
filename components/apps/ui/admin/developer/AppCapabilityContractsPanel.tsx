/** Shows what installed apps can do and takes one capability into the draft as an action; the server restores the action from its provider and compiles the whole draft. */
import { useState } from "react";
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type {
  Action,
  Manifest,
} from "../../../../../frontend/src/shared/apps/native/types";
import { useAppCapabilityText } from "../../../../../frontend/src/shared/i18n/app-capability-i18n";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import { compile } from "./app-model";
import CapabilityOverlaps from "./CapabilityOverlaps";
import type {
  Contract,
  Inventory,
  Merged,
  Projected,
} from "./system-index-model";
import { useSystemIndexText } from "./system-index-i18n";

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
  const { gapLines } = useSystemIndexText();
  const [inventory, setInventory] = useState<Inventory | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");

  /** Refusals arrive as localized errors of the request layer; the notice shows them as they are. */
  async function run(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await work();
    } catch (reason) {
      setError((reason as Error).message);
    } finally {
      setBusy(false);
    }
  }
  const loadInventory = () =>
    run(async () => {
      setInventory(null);
      setInventory(
        (await request("/api/apps/capability-inventory")) as Inventory,
      );
    });
  const actionOf = (contract: Contract) => contract.transitions[0]?.action;
  const inDraft = (contract: Contract) =>
    (manifest.actions ?? []).some((a) => a.name === actionOf(contract));
  const projectContract = (contract: Contract) =>
    run(async () => {
      const body = { contract, manifest: compile(manifest) };
      if (inDraft(contract)) {
        const merged = (await request(
          "/api/apps/capability-contracts/merge-action",
          body,
        )) as Merged;
        onAddAction(merged.action);
        const lines = [
          t("contractsActionMerged")
            .replace("{name}", merged.action.name)
            .replace("{count}", String(merged.preservedFields.length)),
        ];
        if (merged.conflicts.length)
          lines.push(
            t("contractsConflicts").replace(
              "{fields}",
              merged.conflicts.map((c) => c.field).join(", "),
            ),
          );
        setStatus(lines.join(" "));
        return;
      }
      const projected = (await request(
        "/api/apps/capability-contracts/to-manifest-action",
        body,
      )) as Projected;
      onAddAction(projected.action);
      setStatus(
        t("contractsActionAdded").replace("{name}", projected.action.name),
      );
    });

  // Native modules have no package source; the developer's system index lists them.
  const apps = (inventory?.apps ?? []).filter(
    (app) => app.substrate !== "native",
  );
  const own = apps.filter((app) => app.appId === manifest.id);
  const visibleApps = own.length > 0 ? own : apps;

  return (
    <details className="app-capability-checks">
      <summary>
        <Icon name="box" size={18} />
        <span>{t("contractsTitle")}</span>
        <span className="studio-badge">
          {apps.reduce((count, app) => count + app.contracts.length, 0)}
        </span>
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
          {inventory.duplicates.length > 0 && (
            <Notice tone="warning" title={t("contractsDuplicates")}>
              <CapabilityOverlaps overlaps={inventory.duplicates} />
            </Notice>
          )}
          {visibleApps.length === 0 ? (
            <p>{t("contractsEmpty")}</p>
          ) : (
            <div className="app-capability-examples">
              {visibleApps.map((app) => (
                <article key={app.appId}>
                  <small>
                    {app.appId}@{app.version} · {app.substrate}
                  </small>
                  <span className="studio-badge">
                    {t(app.active ? "contractsActive" : "contractsInactive")}
                  </span>
                  {app.unmappedGaps.length > 0 && (
                    <ul>
                      {gapLines(app.unmappedGaps).map((line) => (
                        <li key={line}>{line}</li>
                      ))}
                    </ul>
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
                        {t(
                          inDraft(contract)
                            ? "contractsUpdateAction"
                            : "contractsAddAction",
                        )}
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
