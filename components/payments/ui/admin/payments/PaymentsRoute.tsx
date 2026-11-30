/** The Studio payments area: payouts and balances, disputes with their evidence, and subscriptions with their plans. */
import { Stack, Tabs } from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { downloadFile } from "../../../../../frontend/src/shared/api/download";
import DisputesView from "./DisputesView";
import PayoutsView from "./PayoutsView";
import SubscriptionsView from "./SubscriptionsView";
import { useMerchantPaymentText } from "./merchant-payments-i18n";
import "../../../../../frontend/src/shared/content/assistant-markdown.css";

export default function PaymentsRoute() {
  const { environment, workspace, request, openEntity, token } = useStudio();
  const t = useMerchantPaymentText();
  const tenant = environment || workspace;
  const onOrder = (id: string) => openEntity("orders", id);
  return (
    <Stack gap="4" className="merchant-payments" key={tenant}>
      <h1>{t("title")}</h1>
      <Tabs
        label={t("sections")}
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
            id: "subscriptions",
            label: t("subscriptions"),
            panel: <SubscriptionsView request={request} onOrder={onOrder} />,
          },
        ]}
      />
    </Stack>
  );
}
