/** Shared native shop header markup; callers supply authorized commands or a read-only preview. Narrow screens get one compact row and a menu drawer; on wider ones the navigation has a row of its own when one row cannot hold every entry. */
import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { collectionURL } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import Icon from "../../shared/ui/Icon";
import { useShopText } from "../../shared/i18n/shop-i18n";
import { useWorkbenchText } from "../../shared/i18n/workbench-i18n";
import "../styles/mobile-header.css";
/** Up to this width of the window the navigation always has its own row. */
const ONE_ROW = 1200;
/** Tries the header as one row and gives the navigation its own row when the last entry would stand outside. */
function arrange(header: HTMLElement) {
  delete header.dataset.stacked;
  const view = header.ownerDocument.defaultView;
  const last = header.querySelector(".shop-bag-button");
  if (!view || !last) return;
  const edge =
    header.getBoundingClientRect().right -
    parseFloat(view.getComputedStyle(header).paddingRight || "0");
  if (
    view.innerWidth <= ONE_ROW ||
    last.getBoundingClientRect().right > edge + 1
  )
    header.dataset.stacked = "true";
}
export default function StorefrontHeaderView({
  displayName,
  collectionLayout = false,
  company = {},
  children,
  navigation,
  busy = false,
  business = false,
  businessDisabled = false,
  adaptation = false,
  count = 0,
  query = "",
  onSearch,
  onBusiness,
  onAccount,
  onMerchant,
  onConsent,
  onBag,
}: {
  displayName: string;
  collectionLayout?: boolean;
  company?: Record<string, string>;
  children?: ReactNode;
  navigation?: ReactNode;
  busy?: boolean;
  business?: boolean;
  businessDisabled?: boolean;
  adaptation?: boolean;
  count?: number;
  query?: string;
  onSearch?: (query: string) => void;
  onBusiness?: () => void;
  onAccount?: () => void;
  onMerchant?: () => void;
  onConsent?: () => void;
  onBag?: () => void;
}) {
  const { s } = useShopText(),
    { w } = useWorkbenchText();
  const [menu, setMenu] = useState(false),
    [search, setSearch] = useState(false),
    menuId = useId(),
    searchId = useId(),
    menuButton = useRef<HTMLButtonElement>(null),
    header = useRef<HTMLElement>(null);
  // After every change of an entry, and again when the window, a font or a late entry changes a width.
  useLayoutEffect(() => {
    if (header.current) arrange(header.current);
  });
  useEffect(() => {
    const shown = header.current;
    if (!shown) return;
    const observer = new ResizeObserver(() => arrange(shown));
    observer.observe(shown);
    for (const part of shown.querySelectorAll("nav > *, select, .shop-brand"))
      observer.observe(part);
    return () => observer.disconnect();
  }, [navigation, children, displayName]);
  const close = () => {
    setMenu(false);
    menuButton.current?.focus();
  };
  useEffect(() => {
    if (!menu) return;
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [menu]);
  // Choosing a destination inside the drawer closes it; the drawer is a menu, not a page.
  const chosen = (action?: () => void) => () => {
    setMenu(false);
    action?.();
  };
  return (
    <header
      ref={header}
      className="shop-nav"
      data-menu={menu ? "open" : undefined}
    >
      <button
        ref={menuButton}
        type="button"
        className="shop-menu-button"
        aria-expanded={menu}
        aria-controls={menuId}
        aria-label={s(menu ? "closeMenu" : "menu")}
        onClick={() => (menu ? close() : setMenu(true))}
      >
        <Icon name={menu ? "close" : "menu"} size={22} />
      </button>
      <a href={collectionURL()} className="shop-brand">
        {company.logoUrl && (
          <img
            src={company.logoUrl}
            alt={displayName}
            className="company-brand-logo"
          />
        )}
        {displayName}
        <span>{"\u00a0/"}</span>
      </a>
      <div
        id={menuId}
        className="shop-nav-menu"
        onClick={(e) => {
          if (e.target === e.currentTarget) close();
        }}
      >
        <div className="shop-nav-menu-panel">
          <nav
            onClick={(e) => {
              if ((e.target as Element).closest("a")) setMenu(false);
            }}
          >
            <a href={collectionURL() + (collectionLayout ? "collection" : "")}>
              {s("collection")}
            </a>
            {navigation}
            {!import.meta.env.VEYNDO_WITHOUT_B2B && (
              <button
                disabled={busy || businessDisabled || !onBusiness}
                onClick={chosen(onBusiness)}
              >
                {business ? s("businessAccount") : s("business")}
              </button>
            )}
            <button disabled={!onAccount} onClick={chosen(onAccount)}>
              {w("account")}
            </button>
            {onMerchant && (
              <button onClick={chosen(onMerchant)}>{s("studio")} ↗</button>
            )}
          </nav>
          {children && <div className="shop-nav-settings">{children}</div>}
          {/* Says that the order of the page is the visitor's own and leads to the choice; the footer always does. */}
          {adaptation && (
            <button
              className="shop-text-button"
              disabled={!onConsent}
              onClick={chosen(onConsent)}
            >
              {w("adaptationOn")}
            </button>
          )}
        </div>
      </div>
      <button
        type="button"
        className="shop-search-button"
        aria-expanded={search}
        aria-controls={searchId}
        aria-label={s("openSearch")}
        disabled={!onSearch}
        onClick={() => setSearch((open) => !open)}
      >
        <Icon name="search" size={20} />
      </button>
      <button
        className="shop-bag-button"
        disabled={busy || !onBag}
        onClick={onBag}
        aria-label={`${s("bag")} ${count}`}
      >
        <Icon name="box" size={18} />
        <span className="shop-bag-label">{s("bag")}</span> <b>{count}</b>
      </button>
      {search && onSearch && (
        <form
          id={searchId}
          role="search"
          className="shop-header-search"
          onSubmit={(e) => {
            e.preventDefault();
            const field = new FormData(e.currentTarget).get("q");
            onSearch(typeof field === "string" ? field.trim() : "");
            setSearch(false);
          }}
        >
          <input
            name="q"
            type="search"
            defaultValue={query}
            aria-label={s("search")}
            placeholder={s("search")}
            autoFocus
          />
          <button type="submit" aria-label={s("search")}>
            <Icon name="arrow" size={18} />
          </button>
        </form>
      )}
    </header>
  );
}
