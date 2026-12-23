/** The clock of the sandbox: what it shows and, after a question, setting it to a later time. */
import { useState } from "react";
import {
  Button,
  Card,
  Field,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import { startOf, useYearFormat } from "./year-format";
import { useYearText } from "./year-i18n";

export default function SandboxClock({
  clock,
  busy,
  onSet,
}: {
  /** Seconds since 1970, or nothing while the sandbox follows the real time. */
  clock: number | null;
  busy: boolean;
  onSet: (at: number) => void;
}) {
  const t = useYearText();
  const { moment } = useYearFormat();
  const [day, setDay] = useState("");
  const [asking, setAsking] = useState(false);
  const at = day ? startOf(day) : NaN;
  const later = at > (clock ?? Date.now() / 1_000);
  return (
    <Card title={t("clock")} level={4}>
      <p>
        {clock === null
          ? t("clockReal")
          : t("clockStands", { time: moment(clock) })}
      </p>
      <Stack direction="row" align="end" gap="3" wrap>
        <Field label={t("clockTo")}>
          <TextInput
            type="date"
            value={day}
            onChange={(event) => {
              setDay(event.target.value);
              setAsking(false);
            }}
          />
        </Field>
        {!asking && (
          <Button
            disabled={busy || !later}
            onClick={() => {
              // Only the first step away from the real time cannot be undone.
              if (clock === null) setAsking(true);
              else onSet(at);
            }}
          >
            {t("clockSet")}
          </Button>
        )}
      </Stack>
      {asking && (
        <Stack role="group" aria-label={t("clockSet")} gap="2">
          <p>{t("clockAsk")}</p>
          <div className="scenario-actions">
            <Button
              disabled={busy}
              onClick={() => {
                setAsking(false);
                onSet(at);
              }}
            >
              {t("yes")}
            </Button>
            <Button onClick={() => setAsking(false)}>{t("no")}</Button>
          </div>
        </Stack>
      )}
    </Card>
  );
}
