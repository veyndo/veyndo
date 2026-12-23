/** Who stands behind an entry of a history, in words: a person, a customer, a payment provider, a caller nobody signed in or the system; never the number of an account. */
import { useCrmText } from "../i18n/crm-i18n";

export function useActorName() {
  const { r } = useCrmText();
  return (actor: string | null | undefined, name?: string | null) => {
    if (name) return name;
    const [, kind, who] = /^(customer|payment):(.+)$/.exec(actor ?? "") ?? [];
    if (kind === "customer")
      return who.includes("@") ? who : r("erasedCustomer");
    if (kind === "payment") return `${r("paymentProvider")} ${who}`;
    if (actor === "anonymous") return r("notSignedIn");
    return r("system");
  };
}
