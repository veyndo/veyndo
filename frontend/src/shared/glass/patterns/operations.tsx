/** Interface patterns that act or keep a record of acts: settings of an action, several actions at once, approvals, comments and the history of an order. */
import { useState } from "react";
import {
  Button,
  Checkbox,
  Field,
  Notice,
  Select,
  TextArea,
} from "../../../kit/ui";
import { useActorName } from "../../history/actor-name";
import { useOrderEventText } from "../../i18n/order-event-text";
import {
  changesSomething,
  isComplete,
  optionsOf,
  withQuantity,
} from "../pattern-input";
import {
  Empty,
  Shown,
  usePatternFormat,
  usePatternView,
} from "../pattern-view";

export function OptionConfigurator() {
  const { t, verbName, fieldName } = usePatternFormat();
  const { actions, busy, quantity, shows, run } = usePatternView();
  const [actionId, setActionId] = useState("");
  const [chosen, setChosen] = useState<Record<string, string | boolean>>({});
  const configurable = actions.filter(
    (action) =>
      action.executable && isComplete(action) && optionsOf(action).length > 0,
  );
  const action =
    configurable.find((one) => one.actionId === actionId) ?? configurable[0];
  if (!action) return <Empty text="noOptions" />;
  const options = optionsOf(action);
  const value = (field: string) =>
    chosen[field] ?? options.find((option) => option.field === field)!.current;
  const choose = (field: string, next: string | boolean) =>
    setChosen((before) => ({ ...before, [field]: next }));
  return (
    <div className="vy-pat-list">
      <Field label={t("actionLabel")}>
        <Select
          value={action.actionId}
          onChange={(e) => {
            setActionId(e.target.value);
            setChosen({});
          }}
        >
          {configurable.map((one) => (
            <option key={one.actionId} value={one.actionId}>
              {[verbName(one.verb), one.modelLockId]
                .filter(Boolean)
                .join(" · ")}
            </option>
          ))}
        </Select>
      </Field>
      {options.map((option) =>
        option.values === "boolean" ? (
          <Checkbox
            key={option.field}
            label={fieldName(option.field)}
            checked={value(option.field) === true}
            onChange={(e) => choose(option.field, e.target.checked)}
          />
        ) : (
          <Field key={option.field} label={fieldName(option.field)}>
            <Select
              value={String(value(option.field))}
              onChange={(e) => choose(option.field, e.target.value)}
            >
              {option.values.map((one) => (
                <option key={one} value={one}>
                  {one}
                </option>
              ))}
            </Select>
          </Field>
        ),
      )}
      <Button
        type="button"
        tone="secondary"
        disabled={busy}
        onClick={() => {
          const args = Object.fromEntries(
            options.map((option) => [option.field, value(option.field)]),
          );
          void run(
            action,
            shows("quantity_stepper")
              ? withQuantity(action, args, quantity)
              : args,
          );
        }}
      >
        {t("runAction")}
      </Button>
    </div>
  );
}

export function BulkActionBar() {
  const { t, verbName } = usePatternFormat();
  const { actions, busy, run } = usePatternView();
  const [selected, setSelected] = useState<readonly string[]>([]);
  const [result, setResult] = useState<{ done: number; all: number }>();
  const complete = actions.filter(
    (action) =>
      action.executable && changesSomething(action) && isComplete(action),
  );
  const chosen = complete.filter((action) =>
    selected.includes(action.actionId),
  );
  return (
    <div className="vy-pat-list">
      {complete.length === 0 ? (
        <Empty text="noBulk" />
      ) : (
        <>
          {complete.map((action) => (
            <Checkbox
              key={action.actionId}
              label={[
                verbName(action.verb),
                action.obligationNodeKey ?? action.modelLockId,
              ]
                .filter(Boolean)
                .join(" · ")}
              checked={selected.includes(action.actionId)}
              onChange={(e) =>
                setSelected((before) =>
                  e.target.checked
                    ? [...before, action.actionId]
                    : before.filter((id) => id !== action.actionId),
                )
              }
            />
          ))}
          <div className="vy-pat-row">
            <span className="vy-glass-action-desc">
              {t("selected", { count: chosen.length })}
            </span>
            <Button
              type="button"
              tone="secondary"
              disabled={busy || chosen.length === 0}
              onClick={() =>
                void (async () => {
                  setResult(undefined);
                  let done = 0;
                  // One after another: a later step may depend on what an earlier one changed.
                  for (const action of chosen)
                    if ((await run(action)).state === "done") done++;
                  setSelected([]);
                  setResult({ done, all: chosen.length });
                })()
              }
            >
              {t("runSelected")}
            </Button>
          </div>
        </>
      )}
      {result && (
        <Notice tone={result.done === result.all ? "positive" : "warning"}>
          {t("bulkResult", result)}
        </Notice>
      )}
    </div>
  );
}

export function ApprovalQueue() {
  const { t, money, stateName, verbName, time } = usePatternFormat();
  const { data, actions, busy, run } = usePatternView();
  return (
    <Shown source={data.approvals} empty="noApprovals">
      {(approvals) => (
        <div className="vy-pat-list">
          {approvals.map((approval) => {
            const approve = actions.find(
              (action) =>
                action.executable &&
                action.verb === "approve_mandate_action" &&
                action.defaults.approvalDigest === approval.approvalDigest,
            );
            return (
              <div
                key={approval.approvalDigest}
                className="vy-pat-row"
                data-approval={approval.approvalDigest}
              >
                <span>
                  <strong>
                    {money({
                      minor: approval.amountMinor,
                      unit: approval.unit,
                    })}
                  </strong>{" "}
                  · {verbName(approval.verb)} · {approval.subject}
                  <br />
                  {t("askedBy", { person: approval.holderPrincipalId })} ·{" "}
                  {stateName(approval.state)} ·{" "}
                  {t("validUntil", { time: time(approval.expiresAtEpochSecs) })}
                </span>
                {approve && (
                  <Button
                    type="button"
                    tone="secondary"
                    disabled={busy}
                    onClick={() => void run(approve)}
                  >
                    {t("approve")}
                  </Button>
                )}
              </div>
            );
          })}
        </div>
      )}
    </Shown>
  );
}

export function CommentThread() {
  const actorName = useActorName();
  const { t, time } = usePatternFormat();
  const { data, busy, addComment } = usePatternView();
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  return (
    <Shown
      source={data.order}
      empty="noOrder"
      isEmpty={(order) => order === null}
    >
      {(order) => {
        const notes = order!.events.filter((event) => event.kind === "note");
        return (
          <div className="vy-pat-list">
            {notes.length === 0 ? (
              <Empty text="noNotes" />
            ) : (
              <ol className="vy-pat-rail">
                {notes.map((note) => (
                  <li key={note.id}>
                    {note.data.text}
                    <br />
                    <small>
                      {time(Date.parse(note.at) / 1000)} ·{" "}
                      {actorName(note.actor, note.actorName)}
                    </small>
                  </li>
                ))}
              </ol>
            )}
            <Field label={t("comment")}>
              <TextArea
                value={text}
                onChange={(e) => setText(e.target.value)}
              />
            </Field>
            <Button
              type="button"
              tone="secondary"
              disabled={busy || saving || !text.trim()}
              onClick={() => {
                setSaving(true);
                setProblem("");
                addComment(text.trim())
                  .then(
                    () => setText(""),
                    (error: unknown) =>
                      setProblem(
                        error instanceof Error ? error.message : String(error),
                      ),
                  )
                  .finally(() => setSaving(false));
              }}
            >
              {t("addComment")}
            </Button>
            {problem && (
              <Notice tone="danger">
                {t("commentFailed", { reason: problem })}
              </Notice>
            )}
          </div>
        );
      }}
    </Shown>
  );
}

export function AuditHistory() {
  const { t, time } = usePatternFormat();
  const eventText = useOrderEventText();
  const actorName = useActorName();
  const { data } = usePatternView();
  return (
    <Shown
      source={data.order}
      empty="noOrder"
      isEmpty={(order) => order === null}
    >
      {(order) =>
        order!.events.length === 0 ? (
          <Empty text="noEvents" />
        ) : (
          <ol className="vy-pat-rail" aria-label={t("pat_audit_history")}>
            {order!.events.map((event) => (
              <li key={event.id}>
                {time(Date.parse(event.at) / 1000)} ·{" "}
                {eventText(event, order!.workflow)} ·{" "}
                {actorName(event.actor, event.actorName)}
              </li>
            ))}
          </ol>
        )
      }
    </Shown>
  );
}
