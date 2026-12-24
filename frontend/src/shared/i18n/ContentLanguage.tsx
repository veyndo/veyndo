/** One content-language selection per editor, distinct from interface language; no writes on selection or fallback. */
import { createContext, useContext, useState, type ReactNode } from "react";
import { contentLocale } from "./content-language";
import { useLocale } from "./i18n";
type Scope = {
  locales: string[];
  mainLocale: string;
  language: string;
  select: (language: string) => void;
  /** The languages the shop has switched on, with their region. */
  regions: string[];
};
/** The name of a content language; an editor with short keys names the language its shop has switched on for them. */
export function languageName(
  code: string,
  regions: string[] | undefined,
  locale: string,
) {
  const named = contentLocale(code, regions ?? []);
  return (
    new Intl.DisplayNames([locale], { type: "language" }).of(named) ?? named
  );
}
const ContentLanguageContext = createContext<Scope | null>(null);
export function ContentLanguage({
  locales,
  mainLocale,
  regions,
  language,
  onLanguageChange,
  children,
}: {
  locales: string[];
  mainLocale: string;
  /** Needed by editors whose `locales` are short keys; an editor inside another one takes over its languages. */
  regions?: string[];
  language?: string;
  onLanguageChange?: (language: string) => void;
  children: ReactNode;
}) {
  const { locale } = useLocale();
  const outer = useContext(ContentLanguageContext);
  const [selected, setSelected] = useState(
    locales.find((l) => l === locale || l === locale.split("-")[0]) ??
      mainLocale,
  );
  const active = language ?? selected;
  const safe = locales.includes(active) ? active : mainLocale;
  return (
    <ContentLanguageContext.Provider
      value={{
        locales,
        mainLocale,
        language: safe,
        regions: regions ?? outer?.regions ?? locales,
        select: (next) => {
          if (!locales.includes(next)) return;
          setSelected(next);
          onLanguageChange?.(next);
        },
      }}
    >
      {children}
    </ContentLanguageContext.Provider>
  );
}
export function useOptionalContentLanguage() {
  return useContext(ContentLanguageContext);
}
export function useContentLanguage(): Scope {
  return (
    useContext(ContentLanguageContext) ?? {
      locales: ["en-GB"],
      mainLocale: "en-GB",
      language: "en-GB",
      select: () => {},
      regions: ["en-GB"],
    }
  );
}
