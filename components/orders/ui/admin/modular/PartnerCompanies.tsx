/** The companies a partner can be; the portal of a company shows the shares that carry its ID. Another reference stays possible. */
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { usePartnerCompanies } from "./partner-companies";

export default function PartnerCompanies({
  id,
  request,
}: {
  id: string;
  request: RequestFn;
}) {
  return (
    <datalist id={id}>
      {usePartnerCompanies(request).map((company) => (
        <option key={company.id} value={company.id}>
          {company.name}
        </option>
      ))}
    </datalist>
  );
}
