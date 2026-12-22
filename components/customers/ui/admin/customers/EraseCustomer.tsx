/** Erases the person behind a customer account after a confirmation that names what goes and what stays. */
import { useState } from "react";
import { Button } from "../../../../../frontend/src/kit/ui";
import ConfirmDialog from "../../../../../frontend/src/shared/ui/ConfirmDialog";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useEraseCustomerText } from "./erase-customer-i18n";

export default function EraseCustomer({
  request,
  email,
  revision,
  disabled,
  onErased,
  onError,
}: {
  request: RequestFn;
  email: string;
  revision: number;
  disabled: boolean;
  onErased: () => void;
  onError: (message: string) => void;
}) {
  const t = useEraseCustomerText();
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const erase = async () => {
    setAsking(false);
    setBusy(true);
    try {
      await request(
        `/api/merchant/customers/${encodeURIComponent(email)}`,
        { revision },
        "DELETE",
      );
      onErased();
    } catch (e) {
      onError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <Button disabled={disabled || busy} onClick={() => setAsking(true)}>
        {t("action")}
      </Button>
      {asking && (
        <ConfirmDialog
          title={t("title")}
          confirmLabel={t("action")}
          onCancel={() => setAsking(false)}
          onConfirm={() => void erase()}
        >
          <p>{t("what", { customer: email })}</p>
          <p>{t("stays")}</p>
        </ConfirmDialog>
      )}
    </>
  );
}
