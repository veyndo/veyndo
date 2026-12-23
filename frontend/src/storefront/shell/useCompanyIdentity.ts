/** Channel-scoped public brand/legal identity; a failed read is repeated and stale responses cannot leak across tenants or languages. */
import { useEffect, useState } from "react";
import { shopApi, getContentLocale } from "../../shared/api/shop-api";
/** Waits before the next tries, in milliseconds; a busy server gets more time with every one. */
const PAUSES = [500, 2000, 5000, 15000, 30000];
export function useCompanyIdentity(
  shop: string,
  channel: string,
  locale: string,
) {
  const [company, setCompany] = useState<Record<string, string>>({});
  const language = getContentLocale();
  useEffect(() => {
    let active = true;
    let next: ReturnType<typeof setTimeout> | undefined;
    setCompany({});
    const read = async (tried: number) => {
      try {
        const v = await shopApi<{ data: Record<string, string> }>(
          "/store-api/company",
        );
        if (
          new URLSearchParams(location.search).get("sandbox") === "1" &&
          v.data.logoId
        ) {
          try {
            const image = await shopApi<{ dataUrl: string }>(
              `/api/settings/company-logo/${v.data.logoId}`,
            );
            v.data.logoUrl = image.dataUrl;
          } catch {
            delete v.data.logoUrl;
          }
        }
        if (active) setCompany(v.data);
      } catch {
        if (active && tried < PAUSES.length)
          next = setTimeout(() => void read(tried + 1), PAUSES[tried]);
      }
    };
    void read(0);
    return () => {
      active = false;
      clearTimeout(next);
    };
  }, [shop, channel, locale, language]);
  return company;
}
