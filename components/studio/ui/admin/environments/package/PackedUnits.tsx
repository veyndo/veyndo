/** Every part of a business that would leave with what waits for a decision in it, and every part that stays. */
import {
  Badge,
  Button,
  Card,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import { ReasonGroup } from "../../../../../apps/ui/admin/developer/sharing/LeavingFields";
import {
  byReason,
  type Decision,
} from "../../../../../apps/ui/admin/developer/sharing/sharing-model";
import { useUnitNames } from "../useUnitNames";
import ContractFields from "./ContractFields";
import type { PackedUnit, Preview } from "./package-model";
import { usePackageText } from "./package-i18n";

/** Reasons no choice of the owner changes. */
const FIXED = new Set<Preview["left"][number]["reason"]>([
  "undefined",
  "unsealed",
  "undescribed",
  "unreadable",
  "unsold",
]);

function Part({
  unit,
  name,
  names,
  inputs,
  decisions,
  disabled,
  onDecisions,
  onLeaveOut,
}: {
  unit: PackedUnit;
  name: string;
  names: (keys: string[]) => string;
  /** The inputs of the whole business; one name stands for one value. */
  inputs: string[];
  decisions: Decision[];
  disabled: boolean;
  onDecisions: (decisions: Decision[]) => void;
  onLeaveOut: () => void;
}) {
  const { p, change } = usePackageText();
  const open = unit.findings.filter((finding) => !finding.choice).length;
  return (
    <details data-unit={unit.key}>
      <summary>
        {name}{" "}
        {unit.change && (
          <Badge tone={unit.change === "same" ? "neutral" : "accent"}>
            {change(unit.change)}
          </Badge>
        )}{" "}
        {open > 0 && (
          <Badge tone="warning">{p("unitOpen", { count: open })}</Badge>
        )}
      </summary>
      <Stack gap="3">
        {unit.neededBy.length > 0 ? (
          <p>{p("neededBy", { names: names(unit.neededBy) })}</p>
        ) : (
          <Stack direction="row">
            <Button
              type="button"
              size="sm"
              disabled={disabled}
              aria-label={`${p("leaveOut")}: ${name}`}
              onClick={onLeaveOut}
            >
              {p("leaveOut")}
            </Button>
          </Stack>
        )}
        {!unit.findings.length && <p>{p("nothingOpen")}</p>}
        {byReason(unit.findings).map(([reason, findings]) => (
          <ReasonGroup
            key={reason}
            reason={reason}
            findings={findings}
            names={inputs}
            decisions={decisions}
            disabled={disabled}
            onDecisions={onDecisions}
          />
        ))}
        {unit.contract && (
          <details>
            <summary>
              {p("contractLeaves", { count: unit.contract.length })}
            </summary>
            <ContractFields
              label={p("contractLeaves", { count: unit.contract.length })}
              values={unit.contract.map(({ pointer, value }) => [
                pointer,
                value,
              ])}
            />
          </details>
        )}
        {unit.stays.length > 0 && (
          <p>{p("stays", { names: unit.stays.join(", ") })}</p>
        )}
      </Stack>
    </details>
  );
}

export default function PackedUnits({
  preview,
  decisions,
  disabled,
  onDecisions,
  onLeaveOut,
  onTakeAlong,
}: {
  preview: Preview;
  decisions: Record<string, Decision[]>;
  disabled: boolean;
  onDecisions: (unit: string, decisions: Decision[]) => void;
  onLeaveOut: (key: string) => void;
  onTakeAlong: (key: string) => void;
}) {
  const { p, staying, languages } = usePackageText();
  const units = useUnitNames(preview.mainLocale);
  const titles = new Map(preview.units.map((unit) => [unit.key, unit.title]));
  const nameOf = (key: string) => units.full(key, { name: titles.get(key) });
  const names = (keys: string[]) => keys.map(nameOf).join(", ");
  const inputs = preview.inputs.map(({ name }) => name);
  const needs = [
    ...preview.requires.apps,
    ...preview.requires.capabilities,
  ].map(({ id, version }) => `${id} ${version}`);
  return (
    <Stack gap="4">
      <Card title={p("units", { count: preview.units.length })} level={3}>
        <div>
          {preview.units.map((unit) => (
            <Part
              key={unit.key}
              unit={unit}
              name={nameOf(unit.key)}
              names={names}
              inputs={inputs}
              decisions={decisions[unit.key] ?? []}
              disabled={disabled}
              onDecisions={(next) => onDecisions(unit.key, next)}
              onLeaveOut={() => onLeaveOut(unit.key)}
            />
          ))}
        </div>
      </Card>
      {preview.left.length > 0 && (
        <details>
          <summary>{p("left", { count: preview.left.length })}</summary>
          <Stack as="ul" gap="2">
            {preview.left.map(({ key, reason }) => (
              <li key={key}>
                <Stack direction="row" align="center" gap="2" wrap>
                  <span>{nameOf(key)}</span>
                  <small>{staying(reason)}</small>
                  {!FIXED.has(reason) && (
                    <Button
                      type="button"
                      size="sm"
                      disabled={disabled}
                      aria-label={`${p("takeAlong")}: ${nameOf(key)}`}
                      onClick={() => onTakeAlong(key)}
                    >
                      {p("takeAlong")}
                    </Button>
                  )}
                </Stack>
              </li>
            ))}
          </Stack>
        </details>
      )}
      {preview.gone.length > 0 && (
        <p>{p("gone", { names: names(preview.gone) })}</p>
      )}
      {needs.length > 0 && <p>{p("requires", { names: needs.join(", ") })}</p>}
      {inputs.length > 0 && <p>{p("asksFor", { names: inputs.join(", ") })}</p>}
      <p>
        {p("reach", {
          names: languages(preview.languages),
          currency: preview.currency,
        })}
      </p>
    </Stack>
  );
}
