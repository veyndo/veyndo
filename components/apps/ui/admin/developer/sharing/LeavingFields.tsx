/** Everything a version would take out of the shop: each place that waits for the owner, grouped by its reason, and every field with its value. */
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import {
  byReason,
  decide,
  inputName,
  shown,
  type Decision,
  type Finding,
  type Preview,
  type Reason,
} from "./sharing-model";
import { useSharingText } from "./sharing-i18n";

function Place({
  finding,
  names,
  disabled,
  onChoice,
}: {
  finding: Finding;
  names: string[];
  disabled: boolean;
  onChoice: (choice?: Finding["choice"]) => void;
}) {
  const { t, input } = useSharingText();
  const { choice } = finding;
  // An input keeps its name once it was chosen, whatever else is decided.
  const name = choice?.as === "input" ? choice.name : inputName(finding, names);
  return (
    <Stack as="li" gap="2">
      <code>{finding.pointer}</code>
      {finding.excerpt && <q>{finding.excerpt}</q>}
      {finding.releasable || finding.input ? (
        <Field label={t("decision", { place: finding.pointer })}>
          <Select
            value={choice?.as ?? ""}
            disabled={disabled}
            onChange={(event) => {
              const as = event.target.value;
              onChoice(
                as === "release"
                  ? { as }
                  : as === "input"
                    ? { as, name }
                    : undefined,
              );
            }}
          >
            <option value="">{t("undecided")}</option>
            {finding.releasable && (
              <option value="release">{t("release")}</option>
            )}
            {finding.input && (
              <option value="input">
                {t("asInput", { name: `${input(finding.input)} (${name})` })}
              </option>
            )}
          </Select>
        </Field>
      ) : (
        <p>{t("mustChange")}</p>
      )}
    </Stack>
  );
}

/** The places held back for one reason, with a decision for each and one for all of them. */
export function ReasonGroup({
  reason,
  findings,
  names,
  decisions,
  disabled,
  onDecisions,
}: {
  reason: Reason;
  findings: Finding[];
  names: string[];
  decisions: Decision[];
  disabled: boolean;
  onDecisions: (decisions: Decision[]) => void;
}) {
  const { t, reason: word } = useSharingText();
  const open = findings.filter((f) => !f.choice),
    simple = open.filter((f) => f.releasable && !f.input);
  return (
    <div role="group" aria-label={word(reason)}>
      <Stack direction="row" align="center" gap="2" wrap>
        <strong>{word(reason)}</strong>
        <Badge tone={open.length ? "warning" : "positive"}>
          {`${findings.length - open.length} / ${findings.length}`}
        </Badge>
      </Stack>
      <Stack as="ul" gap="3">
        {findings.map((finding) => (
          <Place
            key={finding.pointer}
            finding={finding}
            names={names}
            disabled={disabled}
            onChoice={(choice) =>
              onDecisions(decide(decisions, finding, choice))
            }
          />
        ))}
      </Stack>
      {simple.length > 1 && (
        <Button
          type="button"
          disabled={disabled}
          onClick={() =>
            onDecisions(
              simple.reduce(
                (all, finding) => decide(all, finding, { as: "release" }),
                decisions,
              ),
            )
          }
        >
          {t("releaseAll", { count: simple.length })}
        </Button>
      )}
    </div>
  );
}

export default function LeavingFields({
  offer,
  decisions,
  disabled,
  onDecisions,
}: {
  offer: Preview["offer"];
  decisions: Decision[];
  disabled: boolean;
  onDecisions: (decisions: Decision[]) => void;
}) {
  const { t, locale } = useSharingText();
  const language = (code: string) =>
    new Intl.DisplayNames([locale], { type: "language" }).of(code) ?? code;
  return (
    <Stack gap="4">
      <Notice tone={offer.open ? "warning" : "positive"}>
        {offer.open ? t("open_count", { count: offer.open }) : t("allDecided")}
      </Notice>
      {offer.languages && (
        <Notice tone={offer.languages.length ? "neutral" : "warning"}>
          {offer.languages.length
            ? t("reach", { names: offer.languages.map(language).join(", ") })
            : t("reachNone")}
        </Notice>
      )}
      {byReason(offer.findings).map(([reason, findings]) => (
        <ReasonGroup
          key={reason}
          reason={reason}
          findings={findings}
          names={Object.keys(offer.inputs)}
          decisions={decisions}
          disabled={disabled}
          onDecisions={onDecisions}
        />
      ))}
      {Object.keys(offer.inputs).length > 0 && (
        <p>{t("askedFor", { names: Object.keys(offer.inputs).join(", ") })}</p>
      )}
      <Card title={t("leaving", { count: offer.leaving.length })} level={3}>
        <dl
          className="api-response"
          tabIndex={0}
          aria-label={t("leaving", { count: offer.leaving.length })}
        >
          {offer.leaving.map((field) => (
            <div key={field.pointer} data-leaving={field.pointer}>
              <dt>
                <code>{field.pointer}</code>
              </dt>
              <dd>{shown(field.value)}</dd>
            </div>
          ))}
        </dl>
        {offer.stays.length > 0 && (
          <p>{t("stays", { names: offer.stays.join(", ") })}</p>
        )}
      </Card>
    </Stack>
  );
}
