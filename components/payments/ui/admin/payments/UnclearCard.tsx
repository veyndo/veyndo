/** Dashboard card: payment operations that wait for a person. It shows nothing while there are none. */
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useMerchantPaymentText } from "./merchant-payments-i18n";
import { useUnclear } from "./UnclearView";

export default function UnclearCard() {
  const { request, selectTab } = useStudio();
  const t = useMerchantPaymentText();
  const waiting = useUnclear(request).data?.waiting ?? 0;
  if (!waiting) return null;
  return (
    <Notice
      tone="warning"
      title={t("waitingTitle")}
      action={
        <Button tone="secondary" onClick={() => selectTab("payments")}>
          {t("showPayments")}
        </Button>
      }
    >
      {t("waitingHint", { count: waiting })}
    </Notice>
  );
}
