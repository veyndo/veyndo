/** The partner portal: when a company is needed, the offers it takes part in, the orders it earned a share of and what the shop paid out. Shares of other partners are never read. */
import { useState } from "react";
import CommerceLayout from "../../../../../extensions/apps/site-builder/storefront/CommerceLayout";
import type { CompanyContext } from "../../../../../frontend/src/shared/b2b/types";
import { OfferPanel } from "../../../../../frontend/src/shared/commerce/OfferPanels";
import { RecordPanel } from "../../../../../frontend/src/shared/commerce/RecordPanel";
import {
  offerPartners,
  unknownCommitments,
} from "../../../../../frontend/src/shared/commerce/offer-model";
import {
  RecordReader,
  useBuyerCommerce,
  useOffer,
  useOfferModels,
} from "../../../../../frontend/src/shared/commerce/offer-session";
import { publishedOffers } from "../../../../../frontend/src/shared/commerce/surfaces";
import { useB2BText } from "../../../../../frontend/src/shared/i18n/b2b-i18n";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

/** An offer as buyers see it; a partner reads it here and buys in the shop like everybody else. */
function PartnerOffer({ model, locale }: { model: string; locale: string }) {
  const offer = useOffer(model, []);
  return (
    <OfferPanel
      offer={{ ...offer, add: undefined }}
      locale={locale}
      onProduct={() => {}}
    />
  );
}

function PartnerOffers({ company }: { company: string }) {
  const b = useB2BText();
  const { locale } = useLocale();
  const { models = [] } = useOfferModels();
  const { data } = useBuyerCommerce();
  const earned = new Set(data?.shares?.map((share) => share.model?.id));
  const offers = publishedOffers(models).filter(
    (model) =>
      !unknownCommitments(model).length &&
      (earned.has(model.id) || offerPartners(model).has(company)),
  );
  return (
    <section className="vy-sf-directory" aria-label={b("partnerOffers")}>
      <h2>{b("partnerOffers")}</h2>
      {offers.length ? (
        offers.map((offer) => (
          <PartnerOffer key={offer.id} model={offer.id} locale={locale} />
        ))
      ) : (
        <p role="status">{b("partnerOffersNone")}</p>
      )}
    </section>
  );
}

export default function PartnerPortal({
  companies,
  mainLocale,
}: {
  companies: CompanyContext[];
  mainLocale: string;
}) {
  const b = useB2BText();
  const { locale } = useLocale();
  const [picked, setPicked] = useState("");
  const company =
    companies.find((context) => context.companyId === picked) ?? companies[0];
  if (!company) return null;
  return (
    <RecordReader key={company.companyId} company={company.companyId}>
      {companies.length > 1 && (
        <label className="b2b-account">
          {b("partnerCompany")}
          <select
            value={company.companyId}
            onChange={(event) => setPicked(event.target.value)}
          >
            {companies.map((context) => (
              <option key={context.companyId} value={context.companyId}>
                {contentText(context.company.name, locale, mainLocale)}
              </option>
            ))}
          </select>
        </label>
      )}
      <CommerceLayout
        kind="partner"
        sections={{
          payouts: (
            <>
              <RecordPanel kind="appointments" locale={locale} />
              <RecordPanel kind="payouts" locale={locale} />
              <PartnerOffers company={company.companyId} />
            </>
          ),
        }}
      />
    </RecordReader>
  );
}
