/** Who a share of an order belongs to: a company of the shop or the shop itself. Another reference stays possible and is shown as it is. */
import { useContext } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { StudioContext } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { Company } from "../../../../../frontend/src/shared/b2b/types";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

/** ID and name of each company; none while they are read or when the member may not read them. */
export function usePartnerCompanies(request: RequestFn, enabled = true) {
  const { locale } = useLocale();
  const { data } = useRead<{ companies?: Company[]; mainLocale?: string }>(
    request,
    "/api/b2b/companies",
    { body: {}, staleMs: 60_000, enabled },
  );
  return (data?.companies ?? []).map((company) => ({
    id: company.id,
    name:
      contentText(company.data.name, locale, data?.mainLocale ?? "") ||
      company.id,
  }));
}

/** How the ledger names the shop itself. */
const SHOP = "merchant";

/** Names the party of a share. The companies are read only where shares are shown. */
export function usePartyName(request: RequestFn, enabled: boolean) {
  const companies = usePartnerCompanies(request, enabled);
  const studio = useContext(StudioContext);
  /** `unknown` stands for a company this member may not read, where its ID would say nothing. */
  return (id: string, unknown = id) =>
    companies.find((company) => company.id === id)?.name ??
    (id === SHOP || studio?.workspace === id
      ? studio?.workspaceName || unknown
      : unknown);
}
