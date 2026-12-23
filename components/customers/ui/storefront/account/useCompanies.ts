/** The companies and units the signed-in customer belongs to, with what they may do there. */
import { shopApi } from "../../../../../frontend/src/shared/api/shop-api";
import { shopScope } from "../../../../../frontend/src/shared/api/shop-scope";
import type { CompanyContext } from "../../../../../frontend/src/shared/b2b/types";
import { useQuery } from "../../../../../frontend/src/kit/query";

type Companies = {
  elements: CompanyContext[];
  mainLocale: string;
  locales: string[];
};
export function useCompanies(customerId: string, enabled = true) {
  const query = useQuery<Companies>(
    ["account", shopScope(), "companies", customerId],
    () => shopApi<Companies>("/store-api/b2b/contexts", {}),
    { enabled: enabled && !!customerId },
  );
  return query.data;
}

/** The companies whose payouts the customer may see, each once. */
export const partnerCompanies = (companies?: Companies) =>
  (companies?.elements ?? []).filter(
    (context, index, all) =>
      context.member.permissions.includes("payouts") &&
      all.findIndex(
        (other) =>
          other.companyId === context.companyId &&
          other.member.permissions.includes("payouts"),
      ) === index,
  );
