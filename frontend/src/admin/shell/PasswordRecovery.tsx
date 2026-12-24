/** Password recovery by mail: asks for the account's address, or sets the password a mailed link admits. It never signs anyone in. */
import { useEffect, useState, type FormEvent } from "react";
import { Button, Field, TextInput } from "../../kit/ui";
import { shopApi } from "../../shared/api/shop-api";
import { useLocale } from "../../shared/i18n/i18n";
import { useSecurityText } from "../../shared/i18n/security-i18n";
import { BRAND } from "../../shared/ui/Brand";
import "../styles/studio-sign-in.css";

const PREFIX = "#recover/";
/** Takes the link's token out of the address, so that neither the history nor a shared screen keeps it. */
function takeToken(): string {
  if (!location.hash.startsWith(PREFIX)) return "";
  const token = location.hash.slice(PREFIX.length);
  history.replaceState(null, "", `${location.pathname}#recover`);
  return token;
}

export default function PasswordRecovery() {
  const t = useSecurityText();
  const { locale } = useLocale();
  const [token, setToken] = useState(takeToken);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // A link opened in this tab changes only the fragment: the page stays and takes the new token itself.
  useEffect(() => {
    const change = () => {
      const opened = takeToken();
      if (!opened) return;
      setToken(opened);
      setNotice("");
      setError("");
    };
    window.addEventListener("hashchange", change);
    return () => window.removeEventListener("hashchange", change);
  }, []);
  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (busy) return;
    const form = new FormData(event.currentTarget);
    setBusy(true);
    setError("");
    try {
      if (token) {
        await shopApi("/api/auth/recovery/complete", {
          token,
          password: form.get("password"),
        });
        setToken("");
        setNotice(t("recoverDone"));
      } else {
        const sent = await shopApi<{ minutes: number }>("/api/auth/recovery", {
          email: form.get("email"),
          locale,
        });
        setNotice(t("recoverSent").replace("{minutes}", String(sent.minutes)));
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <main className="studio-auth-page">
      <section className="studio-auth-card">
        <div className="studio-auth-mark">
          <img className="veyndo-logo" src={BRAND.logo} alt={BRAND.name} />
        </div>
        <h1>{t("recoverTitle")}</h1>
        {notice ? (
          <p role="status">{notice}</p>
        ) : (
          <>
            <p>{t(token ? "recoverChoose" : "recoverHint")}</p>
            <form className="account-form" onSubmit={submit}>
              {token ? (
                <Field label={t("recoverPassword")}>
                  <TextInput
                    type="password"
                    name="password"
                    autoComplete="new-password"
                    minLength={12}
                    maxLength={128}
                    required
                  />
                </Field>
              ) : (
                <Field label={t("email")}>
                  <TextInput
                    type="email"
                    name="email"
                    autoComplete="email"
                    maxLength={254}
                    required
                  />
                </Field>
              )}
              <Button tone="primary" type="submit" disabled={busy}>
                {t(token ? "recoverSave" : "recoverSend")}
              </Button>
            </form>
          </>
        )}
        {error && (
          <p role="alert" className="commerce-error">
            {error}
          </p>
        )}
        <div className="studio-auth-footer">
          {error && token && (
            <Button
              type="button"
              onClick={() => {
                setToken("");
                setError("");
              }}
            >
              {t("recoverAgain")}
            </Button>
          )}
          <a href="#login">{t("recoverBack")}</a>
        </div>
      </section>
    </main>
  );
}
