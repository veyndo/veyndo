/** The mandate queue of the controlled workspace: each refused action that waits for another person, with its amount and who may approve it. */
import { Button } from "../../kit/ui";
import {
  formatMinorUnits,
  type HeadlessActionEntry,
  type HeadlessApproval,
} from "../../kit/api";
import { useLocale } from "../i18n/i18n";
import { useGlassText } from "../i18n/glass-i18n";

export function MandateQueue({
  approvals,
  actions,
  busy,
  onApprove,
}: {
  approvals: readonly HeadlessApproval[];
  /** Approving actions the reader may run; the server leaves out the reader's own requests. */
  actions: readonly HeadlessActionEntry[];
  busy: boolean;
  onApprove: (action: HeadlessActionEntry) => void;
}) {
  const t = useGlassText();
  const { locale } = useLocale();
  if (!approvals.length) return null;
  return (
    <section aria-label={t("mandateQueueHeading")} data-testid="mandate-queue">
      <h3>{t("mandateQueueHeading")}</h3>
      <ul>
        {approvals.map((approval) => {
          const action = actions.find(
            (a) => a.defaults.approvalDigest === approval.approvalDigest,
          );
          const until = new Date(approval.expiresAtEpochSecs * 1000);
          return (
            <li
              key={approval.approvalDigest}
              data-approval-state={approval.state}
            >
              <strong>
                {formatMinorUnits(approval.amountMinor, approval.unit, locale)}
              </strong>{" "}
              · <code>{approval.verb}</code> · <code>{approval.subject}</code>
              <br />
              {t("mandateHolderLabel")}:{" "}
              <code>{approval.holderPrincipalId}</code>
              {approval.approverPrincipalId && (
                <>
                  {" "}
                  · {t("mandateApproverLabel")}:{" "}
                  <code>{approval.approverPrincipalId}</code>
                </>
              )}{" "}
              · {t("mandateUntilLabel")}: {until.toLocaleString(locale)}{" "}
              {action ? (
                <Button
                  type="button"
                  tone="secondary"
                  disabled={busy}
                  onClick={() => onApprove(action)}
                >
                  {t("approveMandateButton")}
                </Button>
              ) : (
                <span>
                  {approval.state === "approved"
                    ? t("mandateApprovedText")
                    : t("mandateWaitingText")}
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
