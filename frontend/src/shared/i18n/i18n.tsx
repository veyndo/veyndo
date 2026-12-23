/** i18n: Four-language locale context, UI dictionaries, translated API errors and the language of a visitor who chose none. */
import { en } from "./locales/en";
import { de } from "./locales/de";
import { fr } from "./locales/fr";
import { es } from "./locales/es";
import type { Key, Dictionary } from "./locales/en";
import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
export const locales = {
  "de-DE": "Deutsch",
  "en-GB": "English",
  "fr-FR": "Français",
  "es-ES": "Español",
} as const;
export type Locale = keyof typeof locales;
export const dictionaries: Record<Locale, Dictionary> = {
  "de-DE": de,
  "en-GB": en,
  "fr-FR": fr,
  "es-ES": es,
};
const spoken = (language: string | null): language is Locale =>
  !!language && language in locales;
/** The first language the browser asks for among these: the exact one, else the same language of another region. */
export function askedLanguage(
  offered: readonly string[],
  asked: readonly string[] = navigator.languages,
) {
  const base = (language: string) => language.split("-")[0].toLowerCase();
  for (const wanted of asked) {
    const found =
      offered.find((one) => one.toLowerCase() === wanted.toLowerCase()) ??
      offered.find((one) => base(one) === base(wanted));
    if (found) return found;
  }
}
/** The interface language while nobody chose one: the browser's, until a shop says which languages it sells in. */
let unchosen: Locale | undefined;
/** The interface language a person asked for in the address or chose before. */
export function chosenLocale(): Locale | undefined {
  const requested = new URLSearchParams(location.search).get("language");
  if (spoken(requested)) return requested;
  const saved = localStorage.getItem("rac-locale");
  return spoken(saved) ? saved : undefined;
}
export function getLocale(): Locale {
  return (
    chosenLocale() ??
    unchosen ??
    (askedLanguage(Object.keys(locales)) as Locale | undefined) ??
    "en-GB"
  );
}
/** Content and interface language of a first visit to a shop that sells in these languages. */
export function firstVisit(
  shop: { locales: readonly string[]; mainLocale: string },
  asked: readonly string[] = navigator.languages,
): { content: string; locale: Locale } {
  const content = askedLanguage(shop.locales, asked) ?? shop.mainLocale;
  const locale = [
    content,
    askedLanguage(shop.locales.filter(spoken), asked) ?? null,
    shop.mainLocale,
  ].find(spoken);
  return { content, locale: locale ?? "en-GB" };
}
const LocaleContext = createContext<{
  locale: Locale;
  setLocale: (l: Locale) => void;
  assumeLocale: (l: Locale) => void;
}>({ locale: "de-DE", setLocale: () => {}, assumeLocale: () => {} });
export function LocaleProvider({ children }: { children: ReactNode }) {
  const [locale, set] = useState<Locale>(getLocale);
  const setLocale = (l: Locale) => {
    localStorage.setItem("rac-locale", l);
    if (location.pathname.startsWith("/products/")) {
      const url = new URL(location.href);
      url.searchParams.set("language", l);
      history.replaceState(null, "", url);
    }
    set(l);
  };
  const assumeLocale = (l: Locale) => {
    unchosen = l;
    set(getLocale());
  };
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);
  return (
    <LocaleContext.Provider value={{ locale, setLocale, assumeLocale }}>
      {children}
    </LocaleContext.Provider>
  );
}
/** Read-only nested interface locale for previews; it never changes the merchant preference. */
export function LocaleScope({
  locale,
  children,
}: {
  locale: string;
  children: ReactNode;
}) {
  const supported = locale in locales ? (locale as Locale) : "en-GB";
  return (
    <LocaleContext.Provider
      value={{
        locale: supported,
        setLocale: () => {},
        assumeLocale: () => {},
      }}
    >
      {children}
    </LocaleContext.Provider>
  );
}
/** Sets the language of a visitor who chose none; it is not remembered as a choice. */
export const useAssumedLocale = () => useContext(LocaleContext).assumeLocale;
export const CurrencyContext = createContext("EUR");
export function useLocale() {
  const currency = useContext(CurrencyContext);
  const { locale, setLocale } = useContext(LocaleContext);
  return {
    locale,
    currency,
    setLocale,
    t: (key: Key, values: Record<string, string | number> = {}) =>
      Object.entries(values).reduce(
        (s, [k, v]) => s.replaceAll(`{${k}}`, String(v)),
        dictionaries[locale][key],
      ),
    money: (n: number) =>
      new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
      }).format(n),
    number: (n: number) => new Intl.NumberFormat(locale).format(n),
    date: (s: string) =>
      new Intl.DateTimeFormat(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      }).format(new Date(s)),
  };
}
