/** The Studio payments area: payouts and balances, disputes with their evidence, operations without a known result, the risk review queue with its policy, and subscriptions with their plans. */
import { useState } from "react";
import { Stack, Tabs } from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { downloadFile } from "../../../../../frontend/src/shared/api/download";
import DisputesView from "./DisputesView";
import PayoutsView from "./PayoutsView";
import RiskView from "./RiskView";
import SubscriptionsView from "./SubscriptionsView";
import UnclearView, { useUnclear } from "./UnclearView";
import { useMerchantPaymentText } from "./merchant-payments-i18n";
import { useRiskText } from "./risk-i18n";
import "../../../../../frontend/src/shared/content/assistant-markdown.css";

export default function PaymentsRoute() {
  const { environment, workspace, request, openEntity, token, access } =
    useStudio();
  const t = useMerchantPaymentText();
  const r = useRiskText();
  const tenant = environment || workspace;
  const onOrder = (id: string) => openEntity("orders", id);
  const waiting = useUnclear(request).data?.waiting ?? 0;
  const [section, setSection] = useState<string>();
  return (
    <Stack gap="4" className="merchant-payments" key={tenant}>
      <h1>{t("title")}</h1>
      <Tabs
        label={t("sections")}
        // A decision that waits comes first until the merchant picks a section.
        value={section ?? (waiting ? "unclear" : "payouts")}
        onChange={setSection}
        items={[
          {
            id: "payouts",
            label: t("payouts"),
            panel: (
              <PayoutsView
                request={request}
                onOrder={onOrder}
                download={(path) =>
                  downloadFile(path, {
                    Authorization: `Bearer ${token}`,
                    "x-tenant": tenant,
                  })
                }
              />
            ),
          },
          {
            id: "disputes",
            label: t("disputes"),
            panel: <DisputesView request={request} onOrder={onOrder} />,
          },
          {
            id: "unclear",
            label: waiting
              ? t("unclearCount", { count: waiting })
              : t("unclear"),
            panel: (
              <UnclearView
                request={request}
                canManage={access.includes("payments.manage")}
                onOrder={onOrder}
              />
            ),
          },
          {
            id: "risk",
            label: r("risk"),
            panel: <RiskView request={request} onOrder={onOrder} />,
          },
          {
            id: "subscriptions",
            label: t("subscriptions"),
            panel: <SubscriptionsView request={request} onOrder={onOrder} />,
          },
        ]}
      />
    </Stack>
  );
}
