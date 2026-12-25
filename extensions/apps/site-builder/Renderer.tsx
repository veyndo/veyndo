/** Shared page renderer: Studio previews and published shops use exactly these registered components. */
import { mediaImage } from "../../../frontend/src/shared/media/product-media";
import {
  useEffect,
  useRef,
  type CSSProperties,
  type ReactElement,
  type ReactNode,
} from "react";
import type { Block, Page, Theme } from "./model";
import { defaultTheme, fonts, explicitTheme } from "./model";
import { brandVariables } from "../../../frontend/src/kit/tokens";
import { contentText } from "../../../frontend/src/shared/i18n/content-language";
import RichDescription from "../../../frontend/src/shared/content/RichDescription";
import type { RequestFn } from "../../../frontend/src/shared/api/types";
import type { Product } from "../../../frontend/src/shared/api/shop-api";
import PublicFormBlock from "../../../frontend/src/shared/apps/PublicFormBlock";
import { AppSurfaceSlot } from "../../../frontend/src/shared/apps/AppSurfaces";
import { useEditorText } from "./studio/editor-i18n";
import AppElement from "./AppElement";
import { layoutKind } from "./commerce-layout";
import { SitePart } from "./site-parts";
import { cellStyle, linkHref, sectionStyle } from "./section-style";
import { mediaSrc, useMediaScope } from "./site-media";
import type { Parent } from "./commands";
import "./site.css";
import "./cinematic/cinematic.css";
import { observeScenes } from "./cinematic/scenes";
import {
  OfferSession,
  useHasOfferSession,
  useShownPrice,
} from "../../../frontend/src/shared/commerce/offer-session";
export type SiteProduct = Partial<
  Pick<
    Product,
    "product_number" | "calculated_price" | "withoutDelivery" | "withDelivery"
  >
> & {
  id: string;
  name: string;
  price: number;
  currency?: string;
  description?: string;
  stock?: number;
  extra?: Product["extra"];
  media: { id: string; url: string; view: string }[];
};
/** Reusable section pages (`global-…`) are shown inside other pages, never as pages of their own. */
export const isGlobal = (page: Page) => page.slug.startsWith("global-");
export function themeStyle(theme: Theme): CSSProperties {
  const t = { ...defaultTheme, ...explicitTheme(theme) };
  const rgb = String(t.accent)
    .slice(1)
    .match(/../g)!
    .map((h) => {
      const c = parseInt(h, 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
  const luminance = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
  return {
    "--site-accent": t.accent,
    "--site-accent-text": luminance > 0.179 ? "#000000" : "#ffffff",
    "--site-background": t.background,
    "--site-foreground": t.foreground,
    "--site-radius": `${t.radius}px`,
    "--site-spacing": `${t.spacing}px`,
    "--site-columns": t.columns,
    fontFamily: t.brand ? "var(--vy-font-family)" : fonts[t.font ?? "sans"],
    ...(t.brand ? brandVariables(t.brand) : {}),
  } as CSSProperties;
}
export default function SiteRenderer({
  page,
  pages = [],
  products,
  theme,
  language,
  mainLocale,
  request,
  channel,
  selected,
  onSelect,
  onInline,
  onProduct,
  onAdd,
  decorate,
  trailing,
  nativeSections,
  embedded = false,
  parent,
  cellTrailing,
}: {
  /** Sections inside a column or reusable section: no navigation, chrome or page-level slots. */
  embedded?: boolean;
  /** The column these sections sit in, passed to `decorate`. */
  parent?: Parent;
  /** Studio drop zone at the end of a column. */
  cellTrailing?: (parent: Parent, count: number) => ReactNode;
  page: Page;
  pages?: Page[];
  products: SiteProduct[];
  theme: Theme;
  language: string;
  mainLocale: string;
  request: RequestFn;
  channel: string;
  selected?: string;
  /** `additive` (Shift/⌘/Ctrl) adds the section to a multi-selection. */
  onSelect?: (id: string, additive?: boolean) => void;
  onInline?: (id: string, text: string) => void;
  onProduct?: (id: string) => void;
  onAdd?: (id: string, quantity?: number) => void;
  decorate?: (
    block: Block,
    index: number,
    section: ReactElement,
    parent?: Parent,
  ) => ReactNode;
  trailing?: ReactNode;
  nativeSections?: Record<string, ReactNode>;
}) {
  const t = useEditorText(),
    scope = useMediaScope(),
    offers = useHasOfferSession(),
    preview = !!onSelect;
  // One scroll-scene driver per page; nested renderers (columns, reusable sections) share it.
  const root = useRef<HTMLElement>(null);
  useEffect(
    () => (embedded || !root.current ? undefined : observeScenes(root.current)),
    [embedded],
  );
  const commerce = !!nativeSections && layoutKind(page);
  const text = (map: Parameters<typeof contentText>[0]) =>
    contentText(map, language, mainLocale);
  const chrome = theme.chrome;
  /** Preview clicks select instead of navigating; the shop follows product links through its own route. */
  const follow = (
    event: { preventDefault: () => void; stopPropagation: () => void },
    link: NonNullable<Block["link"]>,
  ) => {
    if (preview) {
      event.preventDefault();
      return;
    }
    if (link.kind === "product" && onProduct) {
      event.preventDefault();
      event.stopPropagation();
      onProduct(link.target);
    }
  };
  const chromeProps = (id: string) =>
    preview
      ? {
          tabIndex: 0,
          role: "button",
          onClick: (e: {
            preventDefault: () => void;
            stopPropagation: () => void;
          }) => {
            e.preventDefault();
            e.stopPropagation();
            onSelect?.(id);
          },
          onKeyDown: (e: { key: string; preventDefault: () => void }) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onSelect?.(id);
            }
          },
        }
      : {};
  const shownPrice = useShownPrice();
  const money = (p: SiteProduct) =>
    new Intl.NumberFormat(language, {
      style: "currency",
      currency: p.currency ?? "EUR",
    }).format(shownPrice(p).unitPrice);
  const sheet = (
    <article
      ref={root}
      // A page's own motion intensity (for example a cinematic landing page) governs its scenes.
      data-motion={!embedded && theme.motion ? theme.motion : undefined}
      className={`site-document${preview ? " is-design-preview" : ""}`}
      style={themeStyle(theme)}
      data-site-page={page.id}
      data-commerce-layout={commerce || undefined}
    >
      {!nativeSections && !embedded && text(chrome?.announcement ?? {}) && (
        <p
          className={`site-announcement site-chrome${selected === "chrome.announcement" ? " is-selected" : ""}`}
          data-chrome="announcement"
          {...chromeProps("chrome.announcement")}
        >
          {text(chrome!.announcement!)}
        </p>
      )}
      {!nativeSections && !embedded && chrome?.navigation?.length ? (
        <nav
          className={`site-navigation site-chrome${selected === "chrome.navigation" ? " is-selected" : ""}`}
          aria-label={text(page.title)}
          data-chrome="navigation"
          {...chromeProps("chrome.navigation")}
        >
          {chrome.navigation.map((item) => (
            <a
              key={item.id}
              href={linkHref(item.link)}
              onClick={(e) => follow(e, item.link)}
            >
              {text(item.label) || item.link.target}
            </a>
          ))}
        </nav>
      ) : null}
      {!nativeSections &&
        !embedded &&
        !chrome?.navigation?.length &&
        pages.filter(
          (p) =>
            p.kind !== "article" &&
            p.status !== "archived" &&
            !layoutKind(p) &&
            !isGlobal(p),
        ).length > 1 && (
          <nav className="site-navigation" aria-label={text(page.title)}>
            {pages
              .filter(
                (p) =>
                  p.kind !== "article" &&
                  p.status !== "archived" &&
                  !layoutKind(p) &&
                  !isGlobal(p),
              )
              .map((p) => (
                <a
                  key={p.id}
                  href={`#page/${encodeURIComponent(p.slug)}`}
                  onClick={preview ? (e) => e.preventDefault() : undefined}
                >
                  {text(p.title)}
                </a>
              ))}
          </nav>
        )}
      {page.content.blocks.length === 0 && !embedded && (
        <p className="site-empty">{t("empty")}</p>
      )}
      {page.content.blocks.map((b, index) => {
        if (b.kind === "native") {
          const section = (
            <div
              key={b.id}
              data-block-id={b.id}
              className={
                selected === b.id
                  ? "site-native-section is-selected"
                  : "site-native-section"
              }
              tabIndex={preview ? 0 : undefined}
              aria-label={preview ? text(b.text) : undefined}
              onClick={
                preview
                  ? (event) => {
                      if ((event.target as Element).closest("a"))
                        event.preventDefault();
                      onSelect(b.id);
                    }
                  : undefined
              }
              onKeyDown={
                preview
                  ? (event) => {
                      if (
                        event.target === event.currentTarget &&
                        event.key === "Enter"
                      )
                        onSelect(b.id);
                    }
                  : undefined
              }
            >
              {nativeSections?.[b.id]}
            </div>
          );
          return decorate ? decorate(b, index, section, parent) : section;
        }
        if (b.kind === "columns") {
          // Columns hold ordinary sections, rendered by this same renderer inside each cell.
          const look = sectionStyle(b);
          const cells = b.cells ?? [];
          const section = (
            <section
              key={b.id}
              data-block-id={b.id}
              tabIndex={preview ? 0 : undefined}
              aria-label={preview ? text(b.text) || b.kind : undefined}
              className={`site-section site-columns${selected === b.id ? " is-selected" : ""}`}
              style={{ ...look.style, ...(decorate ? {} : look.layoutStyle) }}
              {...look.attrs}
              {...(decorate ? {} : look.layout)}
              onClick={
                preview
                  ? (e) => {
                      e.stopPropagation();
                      onSelect(b.id, e.shiftKey || e.metaKey || e.ctrlKey);
                    }
                  : undefined
              }
            >
              <div className="site-columns-grid">
                {cells.map((cell) => {
                  const here = { section: b.id, cell: cell.id };
                  return (
                    <div
                      key={cell.id}
                      className="site-cell"
                      data-cell={cell.id}
                      style={cellStyle(cell, cells.length)}
                    >
                      <SiteRenderer
                        embedded
                        parent={here}
                        page={{ ...page, content: { blocks: cell.blocks } }}
                        pages={pages}
                        products={products}
                        theme={{ ...theme, chrome: null }}
                        language={language}
                        mainLocale={mainLocale}
                        request={request}
                        channel={channel}
                        selected={selected}
                        onSelect={onSelect}
                        onInline={onInline}
                        onProduct={onProduct}
                        onAdd={onAdd}
                        decorate={decorate}
                        trailing={cellTrailing?.(here, cell.blocks.length)}
                      />
                    </div>
                  );
                })}
              </div>
            </section>
          );
          return decorate ? decorate(b, index, section, parent) : section;
        }
        if (b.kind === "global") {
          // A reusable section shows the shared page's sections; it never nests another global section.
          const shared = pages.find((p) => p.slug === b.global);
          const look = sectionStyle(b);
          const section = (
            <section
              key={b.id}
              data-block-id={b.id}
              data-global={b.global}
              tabIndex={preview ? 0 : undefined}
              aria-label={preview ? text(b.text) || b.global : undefined}
              className={`site-section site-global${selected === b.id ? " is-selected" : ""}`}
              style={{ ...look.style, ...(decorate ? {} : look.layoutStyle) }}
              {...look.attrs}
              {...(decorate ? {} : look.layout)}
              onClick={
                preview
                  ? (e) => {
                      e.stopPropagation();
                      onSelect(b.id, e.shiftKey || e.metaKey || e.ctrlKey);
                    }
                  : undefined
              }
            >
              {shared ? (
                <SiteRenderer
                  page={{
                    ...shared,
                    content: {
                      blocks: shared.content.blocks.filter(
                        (x) => x.kind !== "global",
                      ),
                    },
                  }}
                  products={products}
                  theme={{ ...theme, chrome: null }}
                  language={language}
                  mainLocale={mainLocale}
                  request={request}
                  channel={channel}
                  onProduct={onProduct}
                  onAdd={onAdd}
                />
              ) : (
                preview && <p className="site-empty">{b.global}</p>
              )}
            </section>
          );
          return decorate ? decorate(b, index, section, parent) : section;
        }
        const title = text(b.text),
          rows =
            b.productMode === "selected" || b.products.length
              ? products.filter((p) => b.products.includes(p.id))
              : products;
        const photo =
          b.image || (b.kind === "hero" ? mediaImage(rows[0]?.media) : "");
        const look = sectionStyle(b);
        const cta = b.link && (
          <a
            className="site-cta"
            href={linkHref(b.link)}
            data-link-kind={b.link.kind}
            onClick={(e) => follow(e, b.link!)}
          >
            {text(b.link.label ?? {}) ||
              (b.link.kind === "product"
                ? (products.find((p) => p.id === b.link!.target)?.name ??
                  t("buy"))
                : t("more"))}{" "}
            ↗
          </a>
        );
        const section = (
          <section
            key={b.id}
            data-block-id={b.id}
            data-vy-reveal={
              preview || index === 0 || b.style?.base?.motion === "none"
                ? undefined
                : ""
            }
            tabIndex={preview ? 0 : undefined}
            aria-label={preview ? title || b.kind : undefined}
            className={`site-section site-${b.kind}${selected === b.id ? " is-selected" : ""}`}
            style={{ ...look.style, ...(decorate ? {} : look.layoutStyle) }}
            {...look.attrs}
            {...(decorate ? {} : look.layout)}
            onClick={
              preview
                ? (e) => {
                    e.stopPropagation();
                    onSelect(b.id, e.shiftKey || e.metaKey || e.ctrlKey);
                  }
                : undefined
            }
            onKeyDown={
              preview
                ? (e) => {
                    if (e.key === "Enter") onSelect(b.id);
                  }
                : undefined
            }
          >
            <div className="site-section-content">
              {title && (
                <h2
                  contentEditable={!!onInline && selected === b.id}
                  suppressContentEditableWarning
                  onBlur={(e) => {
                    const value = e.currentTarget.textContent ?? "";
                    if (onInline && value !== title) onInline(b.id, value);
                  }}
                >
                  {title}
                </h2>
              )}
              {b.rich && (
                <RichDescription
                  blocks={
                    b.rich[language] ??
                    b.rich[language.split("-")[0]] ??
                    b.rich[mainLocale] ??
                    b.rich[mainLocale.split("-")[0]] ??
                    []
                  }
                />
              )}
              {cta}
              {b.kind === "hero" && !b.link && rows[0] && (
                <button
                  className="site-cta"
                  type="button"
                  onClick={(e) => {
                    if (preview) return;
                    e.stopPropagation();
                    onProduct?.(rows[0].id);
                  }}
                >
                  {rows[0].name} ↗
                </button>
              )}
            </div>
            {photo && ["hero", "image"].includes(b.kind) && (
              <figure>
                <img
                  src={mediaSrc(photo, scope)}
                  alt={
                    b.imageAlt?.[language] ??
                    b.imageAlt?.[language.split("-")[0]] ??
                    b.imageAlt?.[mainLocale] ??
                    b.imageAlt?.[mainLocale.split("-")[0]] ??
                    title
                  }
                  loading={b.kind === "hero" ? "eager" : "lazy"}
                />
                {text(b.caption ?? {}) && (
                  <figcaption>{text(b.caption ?? {})}</figcaption>
                )}
              </figure>
            )}
            {b.kind === "products" && (
              <div className="site-product-grid">
                {rows.map((p) => (
                  <article key={p.id} className="site-product">
                    <button
                      className="site-product-link"
                      onClick={(e) => {
                        if (preview) return;
                        e.stopPropagation();
                        onProduct?.(p.id);
                      }}
                    >
                      {mediaImage(p.media) && (
                        <img
                          src={mediaImage(p.media)}
                          alt={p.name}
                          loading="lazy"
                        />
                      )}
                      <strong>{p.name}</strong>
                      <span>{money(p)}</span>
                    </button>
                    <button
                      className="site-cta"
                      disabled={preview}
                      onClick={(e) => {
                        e.stopPropagation();
                        onAdd?.(p.id);
                      }}
                    >
                      {t("buy")}
                    </button>
                  </article>
                ))}
              </div>
            )}
            {b.kind === "part" && (
              <SitePart
                block={b}
                products={products}
                language={language}
                mainLocale={mainLocale}
                preview={preview}
                channel={channel}
                onAdd={onAdd}
                onProduct={onProduct}
              />
            )}
            {b.kind === "app" && b.extension && (
              <AppElement
                element={b.extension}
                channel={channel}
                preview={preview}
              />
            )}
            {b.kind === "form" && (
              <PublicFormBlock
                key={`${page.id}:${b.id}:${language}`}
                block={b}
                page={page.id}
                channel={channel}
                language={language}
                mainLocale={mainLocale}
                request={request}
                preview={preview}
              />
            )}
            {b.kind === "articles" && (
              <div className="site-articles">
                {pages
                  .filter(
                    (p) =>
                      p.kind === "article" &&
                      (!page.category || p.category === page.category),
                  )
                  .map((p) => (
                    <a
                      key={p.id}
                      href={`#page/${encodeURIComponent(p.slug)}`}
                      onClick={preview ? (e) => e.preventDefault() : undefined}
                    >
                      <small>
                        {p.category} · {p.author}
                      </small>
                      <h3>{text(p.title)}</h3>
                      <span>↗</span>
                    </a>
                  ))}
              </div>
            )}
          </section>
        );
        return decorate ? decorate(b, index, section, parent) : section;
      })}
      {trailing}
      {!nativeSections && !embedded && text(chrome?.footer ?? {}) && (
        <p
          className={`site-footer-note site-chrome${selected === "chrome.footer" ? " is-selected" : ""}`}
          data-chrome="footer"
          {...chromeProps("chrome.footer")}
        >
          {text(chrome!.footer!)}
        </p>
      )}
      {!preview && !embedded && page.slug === "home" && (
        <AppSurfaceSlot
          location="storefront.home"
          context={{ salesChannel: channel }}
        />
      )}
    </article>
  );
  // The shop provides the shopper's session; a designer preview reads the same live offers without buying.
  return offers ? (
    sheet
  ) : (
    <OfferSession
      scope={JSON.stringify(["preview", scope.shop, channel, language])}
      tenant={scope.shop ?? ""}
      locale={language}
      request={request}
      buyer="preview"
    >
      {sheet}
    </OfferSession>
  );
}
