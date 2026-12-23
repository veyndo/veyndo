/** Decides the language of a first visit before the shop loads: what the browser asks for among the languages of the shop, else its main language; a choice in the address or from an earlier visit wins. */
import { useEffect, useState, type ReactNode } from "react";
import { shopApi } from "../../shared/api/shop-api";
import {
  chosenLocale,
  firstVisit,
  useAssumedLocale,
} from "../../shared/i18n/i18n";

/** A shop that does not say in time which languages it has opens in the language of the browser. */
const PATIENCE = 3000;

export default function VisitorLanguage({ children }: { children: ReactNode }) {
  const assume = useAssumedLocale();
  const [decided, setDecided] = useState(() => !!chosenLocale());
  useEffect(() => {
    if (decided) return;
    let waiting = true;
    const decide = (shop?: {
      availableLocales?: string[];
      mainLocale?: string;
    }) => {
      if (!waiting) return;
      waiting = false;
      if (shop?.mainLocale) {
        const { content, locale } = firstVisit({
          locales: shop.availableLocales ?? [],
          mainLocale: shop.mainLocale,
        });
        const address = new URL(location.href);
        // A language without its own interface is named in the address, as the language menu does.
        if (content !== locale && !address.searchParams.has("language")) {
          address.searchParams.set("language", content);
          history.replaceState(history.state, "", address);
        }
        assume(locale);
      }
      setDecided(true);
    };
    const patience = setTimeout(decide, PATIENCE);
    shopApi<{ availableLocales?: string[]; mainLocale?: string }>(
      "/store-api/context",
    ).then(decide, () => decide());
    return () => {
      waiting = false;
      clearTimeout(patience);
    };
  }, []);
  return decided ? children : <div role="status">…</div>;
}
