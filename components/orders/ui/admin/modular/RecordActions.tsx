/** The steps the server offers for one record: each opens a form that names the record, says what happens and records only after the member confirms. */
import { useId, useState } from "react";
import {
  Button,
  Checkbox,
  Dialog,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import {
  formatMinorUnits,
  minorUnitDigits,
} from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { meterUnitName } from "../../../../../frontend/src/shared/i18n/meter-units-i18n";
import EndPartPreview, { END_PART } from "./EndPartPreview";
import PartnerCompanies from "./PartnerCompanies";
import SetOffPreview, { setsOff } from "./SetOffPreview";
import { shareRoles, useRecordText } from "./record-i18n";
import {
  currencyOf,
  offerRoute,
  presets,
  stepArguments,
  type Entered,
  type EnteredShare,
  type EntryProblem,
  type Offer,
  type OfferField,
} from "./record-lists";

function Shares({
  field,
  value,
  request,
  onChange,
}: {
  field: OfferField;
  request: RequestFn;
  value: EnteredShare[];
  onChange: (value: EnteredShare[]) => void;
}) {
  const { r, roleName } = useRecordText();
  const companies = useId();
  const change = (index: number, patch: Partial<EnteredShare>) =>
    onChange(
      value.map((share, at) => (at === index ? { ...share, ...patch } : share)),
    );
  return (
    <Stack>
      <PartnerCompanies id={companies} request={request} />
      {value.map((share, index) => (
        <Stack key={index} gap="2">
          <Field label={r("partner")} required>
            <TextInput
              value={share.partyId}
              list={companies}
              maxLength={200}
              onChange={(e) => change(index, { partyId: e.target.value })}
            />
          </Field>
          <Field label={r("partnerRole")}>
            <Select
              value={share.role}
              onChange={(e) => change(index, { role: e.target.value })}
            >
              {shareRoles.map((role) => (
                <option key={role} value={role}>
                  {roleName(role)}
                </option>
              ))}
            </Select>
          </Field>
          <Field
            label={`${r("partnerAmount")} (${field.currency ?? ""})`}
            required
          >
            <TextInput
              inputMode="decimal"
              value={share.amount}
              onChange={(e) => change(index, { amount: e.target.value })}
            />
          </Field>
          {value.length > 1 && (
            <Button
              type="button"
              size="sm"
              onClick={() => onChange(value.filter((_, at) => at !== index))}
            >
              {r("removeShare", { number: index + 1 })}
            </Button>
          )}
        </Stack>
      ))}
      <Button
        type="button"
        size="sm"
        onClick={() =>
          onChange([...value, { partyId: "", role: "platform", amount: "" }])
        }
      >
        {r("addShare")}
      </Button>
    </Stack>
  );
}

function StepField({
  field,
  entered,
  problem,
  request,
  onChange,
}: {
  request: RequestFn;
  field: OfferField;
  entered: Entered;
  problem?: EntryProblem;
  onChange: (value: Entered[string]) => void;
}) {
  const { locale } = useLocale();
  const { fieldName, problem: problemText } = useRecordText();
  const currency = currencyOf(field, entered);
  const shown = (value?: number) =>
    value === undefined
      ? "…"
      : field.entry === "money" || field.entry === "shares"
        ? formatMinorUnits(value, currency, locale)
        : String(value);
  const error =
    problem &&
    problemText(
      problem === "range" &&
        (field.min === undefined || field.max === undefined)
        ? "invalid"
        : problem,
      { min: shown(field.min), max: shown(field.max) },
    );
  const label =
    field.entry === "money" && currency
      ? `${fieldName(field.name)} (${currency})`
      : fieldName(field.name);
  if (field.entry === "flag")
    return (
      <Checkbox
        label={label}
        checked={entered[field.name] === true}
        onChange={(e) => onChange(e.target.checked)}
      />
    );
  if (field.entry === "shares")
    return (
      <fieldset>
        <legend>{label}</legend>
        <Shares
          field={field}
          value={entered[field.name] as EnteredShare[]}
          request={request}
          onChange={onChange}
        />
        {error && <p role="alert">{error}</p>}
      </fieldset>
    );
  return (
    <Field label={label} required={field.required} error={error}>
      <TextInput
        type={
          field.entry === "moment"
            ? "datetime-local"
            : field.entry === "count"
              ? "number"
              : "text"
        }
        inputMode={field.entry === "money" ? "decimal" : undefined}
        min={field.entry === "count" ? field.min : undefined}
        max={field.entry === "count" ? field.max : undefined}
        step={field.entry === "count" ? 1 : undefined}
        maxLength={field.name === "currency" ? 3 : 200}
        value={String(entered[field.name] ?? "")}
        onChange={(e) => onChange(e.target.value)}
        placeholder={
          field.entry === "money" && currency
            ? (0).toFixed(minorUnitDigits(currency))
            : undefined
        }
      />
    </Field>
  );
}

/** What the server said about a step that did not end well. */
type Failure = { message: string; stale: boolean; uncertain: boolean };
function failureOf(error: unknown): Failure {
  const status = (error as { status?: number } | undefined)?.status;
  return {
    message: error instanceof Error ? error.message : String(error),
    stale: status === 409,
    // Without an answer, or after a fault of the server, the step may still have been recorded.
    uncertain: status === undefined || status >= 500,
  };
}

function StepDialog({
  offer,
  name,
  partName,
  request,
  onClose,
  onDone,
  onStale,
}: {
  offer: Offer;
  name: string;
  partName: (part: string) => string;
  request: RequestFn;
  onClose: () => void;
  onDone: () => void;
  onStale: () => void;
}) {
  const { r, stepName, stepEffect } = useRecordText();
  const { locale } = useLocale();
  const [entered, setEntered] = useState<Entered>(() => {
    const preset = presets(offer);
    // The server names a unit nobody stated in English; it is read and stored in the language of the member.
    return typeof preset.unit === "string"
      ? { ...preset, unit: meterUnitName(1, preset.unit, locale) }
      : preset;
  });
  const [problems, setProblems] = useState<Record<string, EntryProblem>>({});
  const [failure, setFailure] = useState<Failure>();
  const [busy, setBusy] = useState(false);
  // Ending a part can take others along and a set-off names two amounts, so the member reads what happens before confirming.
  const [known, setKnown] = useState(
    offer.operation !== END_PART && !setsOff(offer),
  );
  const route = offerRoute(offer);
  const confirm = async () => {
    if (!route || busy) return;
    const { body, problems: wrong } = stepArguments(offer, entered);
    setProblems(wrong ?? {});
    if (!body) return;
    setBusy(true);
    setFailure(undefined);
    try {
      await request(route, body);
      onDone();
    } catch (error) {
      setFailure(failureOf(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={r("about", { step: stepName(offer.id), record: name })}
      description={stepEffect(offer.id)}
      dismissible={!busy}
      onClose={onClose}
      footer={
        <>
          <Button type="button" disabled={busy} onClick={onClose}>
            {r("cancel")}
          </Button>
          <Button
            type="button"
            tone="primary"
            busy={busy}
            disabled={!route || !known || failure?.stale}
            onClick={() => void confirm()}
          >
            {r(busy ? "running" : "confirm")}
          </Button>
        </>
      }
    >
      {!route && <Notice tone="danger">{r("unknownStep")}</Notice>}
      {failure && (
        <Notice
          tone="danger"
          title={r(failure.uncertain ? "uncertain" : "failed")}
          action={
            (failure.stale || failure.uncertain) && (
              <Button type="button" onClick={onStale}>
                {r("reload")}
              </Button>
            )
          }
        >
          {failure.message}
        </Notice>
      )}
      {offer.operation === END_PART && (
        <EndPartPreview
          offer={offer}
          request={request}
          label={partName}
          onRead={setKnown}
        />
      )}
      {setsOff(offer) && (
        <SetOffPreview offer={offer} request={request} onRead={setKnown} />
      )}
      {offer.fields.map((field) => (
        <StepField
          key={field.name}
          field={field}
          request={request}
          entered={entered}
          problem={problems[field.name]}
          onChange={(value) =>
            setEntered((all) => ({ ...all, [field.name]: value }))
          }
        />
      ))}
    </Dialog>
  );
}

/**
 * The offers of one record as buttons. There is no step beyond the ones the server
 * offered, so a member without a right sees none.
 */
export default function RecordActions({
  offers,
  name,
  partName = (part) => part,
  request,
  onDone,
  onStale,
}: {
  offers: Offer[];
  /** What the steps are about, as the member knows the record. */
  name: string;
  /** What a part of the offer is called, for a step that names several. */
  partName?: (part: string) => string;
  request: RequestFn;
  /** A step was recorded; the record has to be read again. */
  onDone: (step: string) => void;
  /** The offers may be out of date. */
  onStale: () => void;
}) {
  const { r, stepName } = useRecordText();
  const [chosen, setChosen] = useState<Offer>();
  if (!offers.length) return null;
  const about = (offer: Offer) =>
    offer.subject ? `${name} · ${offer.subject}` : name;
  return (
    <Stack
      direction="row"
      gap="2"
      wrap
      role="group"
      aria-label={r("about", { step: r("actions"), record: name })}
    >
      {offers.map((offer, index) => (
        <Button
          key={`${offer.id}:${offer.subject ?? index}`}
          type="button"
          size="sm"
          aria-label={r("about", {
            step: stepName(offer.id),
            record: about(offer),
          })}
          onClick={() => setChosen(offer)}
        >
          {offer.subject
            ? `${stepName(offer.id)} · ${offer.subject}`
            : stepName(offer.id)}
        </Button>
      ))}
      {chosen && (
        <StepDialog
          offer={chosen}
          name={about(chosen)}
          partName={partName}
          request={request}
          onClose={() => setChosen(undefined)}
          onDone={() => {
            setChosen(undefined);
            onDone(stepName(chosen.id));
          }}
          onStale={() => {
            setChosen(undefined);
            onStale();
          }}
        />
      )}
    </Stack>
  );
}
