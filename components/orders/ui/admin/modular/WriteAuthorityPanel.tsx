/** Whether the shop writes records on agreements only, the records that have none yet, taking them over and switching the rule. */
import { useState } from "react";
import {
  Button,
  Card,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useOfferText } from "./offer-i18n";
import "./modular.css";

export type WriteAuthority = {
  strict: boolean;
  /** The server holds every shop to the rule. */
  forced: boolean;
  complete: boolean;
  missing: {
    kind: string;
    count: number;
    /** There are more than were counted. */
    more: boolean;
    examples: string[];
  }[];
  taken?: number;
};

export default function WriteAuthorityPanel({
  request,
  canWrite,
}: {
  request: RequestFn;
  canWrite: boolean;
}) {
  const { o, kindName } = useOfferText();
  const { number } = useLocale();
  const read = useRead<WriteAuthority>(
    request,
    "/api/merchant/commerce/authority",
  );
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{
    tone: "positive" | "danger";
    text: string;
  }>();
  const rule = read.data;

  async function send(step: "takeOver" | "switch") {
    setBusy(true);
    setNotice(undefined);
    try {
      if (step === "switch")
        await request(
          "/api/merchant/commerce/authority",
          { strict: !rule?.strict },
          "PUT",
        );
      else {
        const { taken = 0 } = (await request(
          "/api/merchant/commerce/authority/take-over",
          {},
        )) as WriteAuthority;
        setNotice({
          tone: "positive",
          text: o("takenOver", { count: number(taken) }),
        });
      }
    } catch (error) {
      setNotice({
        tone: "danger",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setBusy(false);
      read.refetch();
    }
  }

  return (
    <Card level={2} title={o("rule")} aria-label={o("rule")}>
      <p>{o("ruleHint")}</p>
      {notice && <Notice tone={notice.tone}>{notice.text}</Notice>}
      {read.status === "error" && (
        <Notice
          tone="danger"
          action={
            <Button type="button" onClick={() => read.refetch()}>
              {o("retry")}
            </Button>
          }
        >
          {(read.error as Error).message}
        </Notice>
      )}
      {rule && (
        <>
          <p role="status">
            <strong>{o(rule.strict ? "ruleOn" : "ruleOff")}</strong>{" "}
            {rule.forced && o("ruleForced")}{" "}
            {o(rule.complete ? "complete" : "missing")}
          </p>
          {rule.missing.length > 0 && (
            <ul className="model-list">
              {rule.missing.map(({ kind, count, more, examples }) => (
                <li key={kind}>
                  {kindName(kind)}:{" "}
                  {o("missingCount", {
                    count: more
                      ? o("moreThan", { count: number(count) })
                      : number(count),
                    examples: examples.join(", "),
                  })}
                </li>
              ))}
            </ul>
          )}
          {canWrite && (
            <Stack direction="row" gap="2" wrap>
              {!rule.complete && (
                <Button
                  type="button"
                  disabled={busy}
                  onClick={() => void send("takeOver")}
                >
                  {o("takeOver")}
                </Button>
              )}
              {!rule.forced && (
                <Button
                  type="button"
                  disabled={busy || (!rule.strict && !rule.complete)}
                  onClick={() => void send("switch")}
                >
                  {o(rule.strict ? "switchOff" : "switchOn")}
                </Button>
              )}
            </Stack>
          )}
        </>
      )}
    </Card>
  );
}
