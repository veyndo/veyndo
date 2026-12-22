/** Recovery uses the entry the server names: the operator's identity service, or this installation's own mailed link. The current editor stays in its tab. */
import { useEffect, useState } from "react";
import { shopApi } from "../api/shop-api";
import { useSecurityText } from "../i18n/security-i18n";
type Entry = { available: boolean; url: string | null; mail?: boolean };
/** The address to open, or none: an identity service must be a plain HTTPS address. */
function target({ available, url, mail }: Entry): string {
  if (!available) return "";
  if (!url) return mail ? "/#recover" : "";
  const next = new URL(url);
  return next.protocol === "https:" && !next.username && !next.password
    ? next.href
    : "";
}
export default function RecoveryLink() {
  const t = useSecurityText(),
    [url, setUrl] = useState("");
  useEffect(() => {
    let active = true;
    void shopApi<Entry>("/api/auth/recovery")
      .then((entry) => {
        if (active) setUrl(target(entry));
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);
  return url ? (
    <a href={url} target="_blank" rel="noopener noreferrer">
      {t("recover")}
    </a>
  ) : null;
}
