/** States how the parts of a composition belong together: one sentence per relation, with only the fields its kind reads and the shop's own judgement beside it. */
import { useId, useState } from "react";
import {
  Button,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  ANCHORS,
  CONDITIONS,
  POLICIES,
  RELATION_KINDS,
  basisPoints,
  stated,
  withShares,
  type ModelRelation,
  type PartnerShare,
} from "./model-relation";
import PartnerCompanies from "./PartnerCompanies";
import { useModularText } from "./modular-i18n";
import { shareRoles, useRecordText } from "./record-i18n";
import { useRelationText, type RelationRefusal } from "./relation-i18n";
import { RelationState, type Judgement } from "./RelationStates";

type Named = { id: string; label: string };
const UNITS = { minutes: 60, hours: 3_600, days: 86_400 } as const;
type Unit = keyof typeof UNITS;

/** The largest unit that states a distance as a whole number. */
const unitOf = (seconds: number): Unit =>
  seconds % UNITS.days === 0 && seconds > 0
    ? "days"
    : seconds % UNITS.hours === 0
      ? "hours"
      : "minutes";

function Choice({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: readonly (readonly [value: string, label: string])[];
  onChange: (value: string) => void;
}) {
  return (
    <Field label={label}>
      <Select value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </Select>
    </Field>
  );
}

/** The time between two parts, entered in the unit the merchant thinks in and sent in seconds. */
function Distance({
  seconds,
  onChange,
}: {
  seconds: number;
  onChange: (seconds: number) => void;
}) {
  const { t } = useRelationText();
  const [unit, setUnit] = useState<Unit>(() => unitOf(seconds));
  const count = seconds / UNITS[unit];
  return (
    <>
      <Field label={t("offsetField")}>
        <TextInput
          inputMode="numeric"
          value={String(count)}
          onChange={(event) => {
            const typed = event.target.value.trim();
            if (/^\d{0,5}$/.test(typed)) onChange(Number(typed) * UNITS[unit]);
          }}
        />
      </Field>
      <Choice
        label={t("unitField")}
        value={unit}
        options={(Object.keys(UNITS) as Unit[]).map((id) => [id, t(id)])}
        onChange={(value) => {
          setUnit(value as Unit);
          onChange(count * UNITS[value as Unit]);
        }}
      />
    </>
  );
}

function ShareRow({
  number,
  share,
  companies,
  onChange,
  onRemove,
}: {
  number: number;
  share: PartnerShare;
  companies: string;
  onChange: (share: PartnerShare) => void;
  onRemove: () => void;
}) {
  const { t } = useRelationText();
  const { r, roleName } = useRecordText();
  const [percent, setPercent] = useState(
    share.shareBps ? String(share.shareBps / 100) : "",
  );
  return (
    <Stack direction="row" gap="3" align="end" wrap>
      <Field label={r("partner")}>
        <TextInput
          value={share.partyId}
          list={companies}
          maxLength={200}
          onChange={(event) =>
            onChange({ ...share, partyId: event.target.value.trim() })
          }
        />
      </Field>
      <Choice
        label={r("partnerRole")}
        value={share.role}
        options={shareRoles
          .filter((role) => role !== "platform")
          .map((role) => [role, roleName(role)])}
        onChange={(role) => onChange({ ...share, role })}
      />
      <Field label={t("percentField")}>
        <TextInput
          inputMode="decimal"
          value={percent}
          onChange={(event) => {
            setPercent(event.target.value);
            // What is no percentage states none, and the shop says so.
            onChange({
              ...share,
              shareBps: basisPoints(event.target.value) ?? 0,
            });
          }}
        />
      </Field>
      <Button type="button" size="sm" onClick={onRemove}>
        {r("removeShare", { number })}
      </Button>
    </Stack>
  );
}

/** The partners of the one amount the parts are paid as. */
function Shares({
  shares,
  request,
  onChange,
}: {
  shares: PartnerShare[];
  request: RequestFn;
  onChange: (shares: PartnerShare[]) => void;
}) {
  const { t } = useRelationText();
  const { r } = useRecordText();
  const companies = useId();
  return (
    <fieldset>
      <legend>{t("sharesField")}</legend>
      <Stack gap="2">
        <PartnerCompanies id={companies} request={request} />
        {shares.map((share, index) => (
          <ShareRow
            key={index}
            number={index + 1}
            share={share}
            companies={companies}
            onChange={(changed) =>
              onChange(shares.map((one, at) => (at === index ? changed : one)))
            }
            onRemove={() => onChange(shares.filter((_, at) => at !== index))}
          />
        ))}
        <Button
          type="button"
          size="sm"
          onClick={() =>
            onChange([...shares, { partyId: "", role: "service", shareBps: 0 }])
          }
        >
          {r("addShare")}
        </Button>
      </Stack>
    </fieldset>
  );
}

function RelationRow({
  relation,
  parts,
  resources,
  first,
  request,
  children,
  onChange,
  onRemove,
}: {
  relation: ModelRelation;
  parts: Named[];
  /** The pools the parts book. */
  resources: string[];
  /** Whether this statement holds the shares of the group. */
  first: boolean;
  request: RequestFn;
  children: React.ReactNode;
  onChange: (relation: ModelRelation) => void;
  onRemove: () => void;
}) {
  const { t, sentence, kindName, conditionName, choiceName } =
    useRelationText();
  const { kind } = relation;
  const label = (id: string) =>
    parts.find((part) => part.id === id)?.label ?? id;
  const names = parts.map(({ id, label }) => [id, label] as const);
  const text = sentence(relation, label);
  const change = (patch: Partial<ModelRelation>) =>
    onChange({ ...relation, ...patch });
  return (
    <fieldset>
      <legend>{text}</legend>
      <Stack gap="2">
        <Stack direction="row" gap="3" align="end" wrap>
          <Choice
            label={t("first")}
            value={relation.from}
            options={names}
            onChange={(from) =>
              // The two parts change places instead of naming one twice.
              change(
                from === relation.to ? { from, to: relation.from } : { from },
              )
            }
          />
          <Choice
            label={t("relation")}
            value={kind}
            options={RELATION_KINDS.map((id) => [id, kindName(id)])}
            onChange={(next) =>
              onChange(stated(next, relation.from, relation.to, resources))
            }
          />
          <Choice
            label={t("second")}
            value={relation.to}
            options={names}
            onChange={(to) =>
              change(to === relation.from ? { to, from: relation.to } : { to })
            }
          />
          {kind === "conditional" && (
            <Choice
              label={t("conditionField")}
              value={relation.condition ?? ""}
              options={CONDITIONS.map((id) => [id, conditionName(id)])}
              onChange={(condition) => change({ condition })}
            />
          )}
          {kind === "shared_resource" && (
            <Choice
              label={t("resourceField")}
              value={relation.resourceKey ?? ""}
              options={[
                ...new Set([relation.resourceKey ?? "", ...resources]),
              ].map((id) => [id, id])}
              onChange={(resourceKey) => change({ resourceKey })}
            />
          )}
          {kind === "compensates_with" && (
            <Choice
              label={t("policyField")}
              value={relation.compensationPolicy ?? ""}
              options={POLICIES.map((id) => [id, choiceName(id)])}
              onChange={(compensationPolicy) => change({ compensationPolicy })}
            />
          )}
          {kind === "temporal_coupling" && (
            <>
              <Choice
                label={t("anchorField")}
                value={relation.temporalAnchor ?? ""}
                options={ANCHORS.map((id) => [id, choiceName(id)])}
                onChange={(temporalAnchor) => change({ temporalAnchor })}
              />
              <Distance
                seconds={relation.offsetSecs ?? 0}
                onChange={(offsetSecs) => change({ offsetSecs })}
              />
            </>
          )}
          <Button
            type="button"
            size="sm"
            aria-label={t("removeOne", { sentence: text })}
            onClick={onRemove}
          >
            {t("remove")}
          </Button>
        </Stack>
        {kind === "shared_settlement" && first && (
          <Shares
            shares={relation.shares ?? []}
            request={request}
            onChange={(shares) => change({ shares })}
          />
        )}
        {children}
      </Stack>
    </fieldset>
  );
}

export default function ModelRelations({
  parts,
  relations,
  resources,
  judgement,
  disabled,
  request,
  onChange,
}: {
  parts: Named[];
  relations: ModelRelation[];
  resources: string[];
  /** What the shop says about these relations; nothing while it is asked. */
  judgement?: Judgement;
  disabled: boolean;
  request: RequestFn;
  onChange: (relations: ModelRelation[]) => void;
}) {
  const { t, refusal } = useRelationText();
  const { partName } = useModularText();
  if (parts.length < 2) return null;
  const labelOf = (id: string) => parts.find((part) => part.id === id)?.label;
  // A refusal can be about a part of an offer among these parts.
  const label = (id: string) => labelOf(id) ?? partName(id, labelOf);
  const reasons = judgement?.reasons ?? [];
  const about = (index?: number) =>
    reasons.filter((reason) => reason.index === index);
  const say = (reason: RelationRefusal) =>
    refusal(reason, label, relations[reason.index ?? -1]?.resourceKey);
  const first = relations.findIndex((one) => one.kind === "shared_settlement");
  const general = about(undefined);
  return (
    <fieldset disabled={disabled}>
      <legend>{t("heading")}</legend>
      <Stack>
        <p>{t("hint")}</p>
        {relations.map((relation, index) => (
          <RelationRow
            key={index}
            relation={relation}
            parts={parts}
            resources={resources}
            first={index === first}
            request={request}
            onChange={(changed) =>
              onChange(
                withShares(
                  relations.map((one, at) => (at === index ? changed : one)),
                ),
              )
            }
            onRemove={() =>
              onChange(
                withShares(
                  relations.filter((_, at) => at !== index),
                  relations.flatMap((one) => one.shares ?? []),
                ),
              )
            }
          >
            <RelationState
              judged={judgement?.relations?.[index]}
              reasons={about(index).map(say)}
              checking={!judgement}
            />
          </RelationRow>
        ))}
        {general.length > 0 && (
          <Notice tone="danger">{general.map(say).join(". ")}</Notice>
        )}
        <Button
          type="button"
          onClick={() =>
            onChange([
              ...relations,
              stated("depends_on", parts[0]!.id, parts[1]!.id),
            ])
          }
        >
          {t("add")}
        </Button>
      </Stack>
    </fieldset>
  );
}
