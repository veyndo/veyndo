/** The page behind the link in the mail about an erasure request: erases the guest only after a click, so that a mail scanner that opens the link changes nothing. */
import { useState } from "react";
import { shopApi } from "../../../../../frontend/src/shared/api/shop-api";
import { useLegalText } from "../../../../../frontend/src/shared/i18n/legal-i18n";

export default function ConfirmErasure({ path }: { path: string }) {
  const { l } = useLegalText();
  const [, request = "", confirmation = ""] = path.split("/");
  const [accountRemains, setAccountRemains] = useState<boolean>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const confirm = async () => {
    setBusy(true);
    setError("");
    try {
      const answer = await shopApi<{ accountRemains: boolean }>(
        "/store-api/account/erasure",
        { request, confirmation },
      );
      setAccountRemains(answer.accountRemains);
    } catch (failed) {
      setError((failed as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <main className="shop-content legal-document">
      <span className="legal-eyebrow">{l("title")}</span>
      <h1>{l("erase")}</h1>
      {accountRemains === undefined ? (
        <>
          <p>{l("confirmErasureHint")}</p>
          {error && <p role="alert">{error}</p>}
          <div className="privacy-actions">
            <button
              className="shop-primary"
              disabled={busy}
              onClick={() => void confirm()}
            >
              {l("confirmErasure")}
            </button>
          </div>
        </>
      ) : (
        <section role="status">
          <h2>{l("guestErased")}</h2>
          {accountRemains && <p>{l("accountRemains")}</p>}
        </section>
      )}
    </main>
  );
}
