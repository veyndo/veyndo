/** The form of one mandate: who, how much in which currency, what for, until when, and from which amount another person approves. Nothing is saved before the person saw what changes. */
import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  Switch,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { childPath } from "../../../../../frontend/src/kit/api";
import { useInvalidateRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import ReviewDialog from "./ReviewDialog";
import { useMandateNames } from "./MandateFacts";
import {
  draftOf,
  emptyDraft,
  EVERYTHING,
  MANDATES,
  termsOf,
  type Draft,
  type Mandate,
  type MandateList,
} from "./mandate-model";
import { useMandateText } from "./mandates-i18n";

type Change = (next: Partial<Draft>) => void;

function Actions({
  draft,
  list,
  error,
  onChange,
}: {
  draft: Draft;
  list: MandateList;
  error?: string;
  onChange: Change;
}) {
  const { m, verbName } = useMandateText();
  const { allowedActions: chosen } = draft;
  const everything = chosen.includes(EVERYTHING);
  const toggle = (verb: string) =>
    onChange({
      allowedActions: chosen.includes(verb)
        ? chosen.filter((one) => one !== verb)
        : [...chosen, verb],
    });
  return (
    <Card title={m("actions")} aria-label={m("actions")}>
      <Stack gap="3">
        <Checkbox
          label={m("everything")}
          aria-invalid={error ? true : undefined}
          checked={everything}
          onChange={() =>
            onChange({ allowedActions: everything ? [] : [EVERYTHING] })
          }
        />
        {!everything &&
          ([true, false] as const).map((money) => (
            <fieldset key={String(money)}>
              <legend>{m(money ? "money" : "noMoney")}</legend>
              <Stack gap="2">
                {list.actions
                  .filter((action) => action.bindsMoney === money)
                  .map(({ verb }) => (
                    <Checkbox
                      key={verb}
                      label={verbName(verb)}
                      checked={chosen.includes(verb)}
                      onChange={() => toggle(verb)}
                    />
                  ))}
              </Stack>
            </fieldset>
          ))}
        {error && <Notice tone="warning">{error}</Notice>}
      </Stack>
    </Card>
  );
}

function Amounts({
  draft,
  currencies,
  wrong,
  onChange,
}: {
  draft: Draft;
  currencies: string[];
  wrong: (field: "limit" | "approvalAbove") => string | undefined;
  onChange: Change;
}) {
  const { m } = useMandateText();
  const choices = [...new Set([...currencies, draft.currency])].filter(Boolean);
  return (
    <Card title={m("limit")} aria-label={m("limit")}>
      <Stack gap="3">
        <Stack direction="row" gap="3" wrap>
          <Field
            label={m("limit")}
            hint={m("limitHint")}
            error={wrong("limit")}
          >
            <TextInput
              inputMode="decimal"
              value={draft.limit}
              onChange={(event) => onChange({ limit: event.target.value })}
            />
          </Field>
          <Field label={m("currency")}>
            <Select
              value={draft.currency}
              onChange={(event) => onChange({ currency: event.target.value })}
            >
              {choices.map((code) => (
                <option key={code}>{code}</option>
              ))}
            </Select>
          </Field>
        </Stack>
        <Field
          label={m("approvalAbove")}
          hint={
            draft.approvalAbove.trim() && !draft.limit.trim()
              ? m("approvalAnyCurrency")
              : m("approvalHint")
          }
          error={wrong("approvalAbove")}
        >
          <TextInput
            inputMode="decimal"
            value={draft.approvalAbove}
            onChange={(event) =>
              onChange({ approvalAbove: event.target.value })
            }
          />
        </Field>
      </Stack>
    </Card>
  );
}

/** Why the server kept the mandate as it was, in the words of the editor. */
type Failure = { word?: "ownRefused" | "stale"; text: string };

function failureOf(problem: unknown): Failure {
  const { status, message } = problem as { status?: number; message?: string };
  if (status === 403) return { word: "ownRefused", text: message ?? "" };
  if (status === 409) return { word: "stale", text: message ?? "" };
  return { text: message ?? String(problem) };
}

export default function MandateEditor({
  id,
  mandate,
  list,
  currencies,
  request,
  onClose,
  onSaved,
}: {
  id: string;
  /** The saved mandate; none for a new one. */
  mandate?: Mandate;
  list: MandateList;
  /** The currencies of the shop, its own first. */
  currencies: string[];
  request: RequestFn;
  onClose: () => void;
  onSaved: () => void;
}) {
  const { m } = useMandateText();
  const names = useMandateNames(list);
  const invalidate = useInvalidateRead(request);
  const [draft, setDraft] = useState<Draft>(() =>
    mandate
      ? draftOf(mandate, currencies[0] ?? "")
      : emptyDraft(currencies[0] ?? ""),
  );
  const form = useRef<HTMLFormElement>(null);
  const [tried, setTried] = useState(0);
  const [reviewing, setReviewing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const { terms, missing } = termsOf(draft, mandate);
  const change: Change = (next) => setDraft((all) => ({ ...all, ...next }));
  const wrong = (field: "limit" | "approvalAbove") =>
    missing.includes(field) ? m("amountWrong") : undefined;
  const path = childPath(MANDATES, id);
  const again = () => {
    invalidate(MANDATES);
    invalidate(path);
  };
  const save = async () => {
    setBusy(true);
    setFailure(undefined);
    try {
      await request(
        path,
        { revision: mandate?.revision ?? 0, ...terms },
        "PUT",
      );
      again();
      onSaved();
    } catch (problem) {
      setFailure(failureOf(problem));
      setReviewing(false);
      setBusy(false);
    }
  };
  // Nobody can give themselves a mandate; the server refuses it, so the form does not offer it.
  const people = list.holders.filter(
    (holder) => holder.active && holder.principalId !== list.you,
  );
  const origins = list.elements.filter(
    (one) => one.id !== id && one.delegatedFrom !== id,
  );
  const lostOrigin =
    draft.delegatedFrom &&
    !origins.some((one) => one.id === draft.delegatedFrom);
  // A check that finds something missing leads there; the form is longer than a screen.
  useEffect(() => {
    if (tried)
      form.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
  }, [tried]);
  const check = (event: FormEvent) => {
    event.preventDefault();
    if (terms) setReviewing(true);
    else setTried((times) => times + 1);
  };
  return (
    <form ref={form} noValidate onSubmit={check}>
      <Stack gap="4">
        {mandate?.own && <Notice>{m("ownNote")}</Notice>}
        <Card>
          {mandate ? (
            <>
              <strong>{names.person(mandate.principalId)}</strong>
              <p>{m("holderHint")}</p>
            </>
          ) : (
            <Field
              label={m("holder")}
              required
              error={
                tried && missing.includes("holder")
                  ? m("chooseMissing")
                  : undefined
              }
            >
              <Select
                value={draft.principalId}
                onChange={(event) =>
                  change({ principalId: event.target.value })
                }
              >
                <option value="">{m("choose")}</option>
                {people.map(({ principalId }) => (
                  <option key={principalId} value={principalId}>
                    {names.person(principalId)}
                  </option>
                ))}
              </Select>
            </Field>
          )}
        </Card>
        <Amounts
          draft={draft}
          currencies={currencies}
          wrong={wrong}
          onChange={change}
        />
        <Actions
          draft={draft}
          list={list}
          error={
            tried && missing.includes("actions")
              ? m("actionsMissing")
              : undefined
          }
          onChange={change}
        />
        <Card>
          <Stack gap="3">
            <Field label={m("until")} hint={m("untilHint")}>
              <TextInput
                type="datetime-local"
                value={draft.until}
                onChange={(event) => change({ until: event.target.value })}
              />
            </Field>
            <Field label={m("origin")} hint={m("originHint")}>
              <Select
                value={draft.delegatedFrom ?? ""}
                onChange={(event) =>
                  change({ delegatedFrom: event.target.value || null })
                }
              >
                <option value="">{m("noOrigin")}</option>
                {lostOrigin && (
                  <option value={draft.delegatedFrom!}>
                    {draft.delegatedFrom}
                  </option>
                )}
                {origins.map((one) => (
                  <option key={one.id} value={one.id}>
                    {m("originNamed", {
                      name: names.person(one.principalId),
                      limit: names.limit(one),
                    })}
                  </option>
                ))}
              </Select>
            </Field>
            <Switch
              label={m("active")}
              checked={draft.active}
              onChange={(active) => change({ active })}
            />
          </Stack>
        </Card>
        {failure && (
          <Notice
            tone="danger"
            title={m("saveFailed")}
            action={
              failure.word === "stale" ? (
                <Button
                  type="button"
                  onClick={() => {
                    again();
                    onClose();
                  }}
                >
                  {m("reload")}
                </Button>
              ) : undefined
            }
          >
            {failure.word ? m(failure.word) : failure.text}
          </Notice>
        )}
        <Stack direction="row" gap="3" wrap>
          <Button type="submit" tone="primary">
            {m(mandate ? "review" : "reviewNew")}
          </Button>
          <Button type="button" onClick={onClose}>
            {m("cancel")}
          </Button>
        </Stack>
        {reviewing && terms && (
          <ReviewDialog
            before={mandate}
            after={terms}
            list={list}
            busy={busy}
            onSave={() => void save()}
            onClose={() => setReviewing(false)}
          />
        )}
      </Stack>
    </form>
  );
}
