/** Confirmation of a consequential operator action: the shop ID typed again and a reason for the audit trail before the action runs. */
import { useState } from "react";
import { Button, Dialog, Field, Notice, TextArea, TextInput } from "../kit/ui";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";

export type Confirmation = { reason: string; confirmShopId: string };

export default function ConfirmAction({
  action,
  shop,
  error,
  onConfirm,
  onClose,
}: {
  /** The localized name of the action in the title. */
  action: string;
  shop: string;
  error?: string;
  onConfirm: (c: Confirmation) => Promise<void>;
  onClose: () => void;
}) {
  const o = usePlatformOperationsText();
  const [reason, setReason] = useState(""),
    [typed, setTyped] = useState(""),
    [busy, setBusy] = useState(false);
  const ready = typed.trim() === shop && reason.trim().length > 0 && !busy;
  const submit = async () => {
    if (!ready) return;
    setBusy(true);
    try {
      await onConfirm({ reason: reason.trim(), confirmShopId: typed.trim() });
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={o("confirmTitle", { action })}
      onClose={onClose}
      dismissible={!busy}
      footer={
        <>
          <Button tone="ghost" disabled={busy} onClick={onClose}>
            {o("cancel")}
          </Button>
          <Button
            tone="danger"
            busy={busy}
            disabled={!ready}
            onClick={() => void submit()}
            data-testid="confirm-action"
          >
            {o("confirm")}
          </Button>
        </>
      }
    >
      {error && <Notice tone="danger">{error}</Notice>}
      <Field label={o("confirmReason")} required>
        <TextArea
          value={reason}
          maxLength={500}
          rows={3}
          onChange={(e) => setReason(e.target.value)}
        />
      </Field>
      <Field label={o("confirmShop", { id: shop })} required>
        <TextInput
          value={typed}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => setTyped(e.target.value)}
        />
      </Field>
    </Dialog>
  );
}
