/** Asks whether an offer that is ordered on its own starts a second order; the cart of the shopper stays as it is either way. */
import { useState } from "react";
import { Button, Dialog, Notice } from "../../kit/ui";
import { separateOrderText as text } from "./separate-order-i18n";
import type { SeparateOrder } from "./useSeparateOrder";

export default function SeparateOrderDialog({
  question,
  onStart,
}: {
  question: NonNullable<SeparateOrder["question"]>;
  onStart: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  return (
    <Dialog
      title={text("title")}
      description={text("why")}
      container={question.host}
      dismissible={!busy}
      onClose={question.dismiss}
      footer={
        <>
          <Button type="button" disabled={busy} onClick={question.dismiss}>
            {text("keep")}
          </Button>
          <Button
            type="button"
            tone="primary"
            busy={busy}
            onClick={() => {
              setBusy(true);
              setError("");
              onStart()
                .catch((failed: Error) => setError(failed.message))
                .finally(() => setBusy(false));
            }}
          >
            {text("start")}
          </Button>
        </>
      }
    >
      <p>{text("how")}</p>
      {error && <Notice tone="danger">{error}</Notice>}
    </Dialog>
  );
}
