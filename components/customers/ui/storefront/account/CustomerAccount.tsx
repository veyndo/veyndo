/** Responsive customer workspace separates authentication, address care and protected purchase details. */
import SavedPaymentMethods from "./SavedPaymentMethods";
import CustomerSubscriptions from "./CustomerSubscriptions";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import type { Cart } from "../../../../../frontend/src/shared/api/shop-api";
import { AppSurfaceSlot } from "../../../../../frontend/src/shared/apps/AppSurfaces";
import AddressBook from "../../../../../frontend/src/shared/customer/AddressBook";
import { useAccountText } from "../../../../../frontend/src/shared/i18n/account-i18n";
import { useCustomerText } from "../../../../../frontend/src/shared/i18n/customer-i18n";
import "../../../../../frontend/src/shared/styles/customers.css";
import "./account.css";
import "./account-polish.css";
import Icon, {
  type IconName,
} from "../../../../../frontend/src/shared/ui/Icon";
import type { AccountPage } from "./account-types";
import { useCustomerAccount } from "./useCustomerAccount";

import { useB2BText } from "../../../../../frontend/src/shared/i18n/b2b-i18n";
import CustomerSignIn from "./CustomerSignIn";
import AccountCommerce from "./AccountCommerce";
import AccountOverview from "./AccountOverview";
import { partnerCompanies, useCompanies } from "./useCompanies";
import ShoppingPreferences from "./ShoppingPreferences";
import AccountProfile, { AccountSecurity } from "./AccountProfile";
import AccountOrderList from "./AccountOrderList";
import AccountOrderDetail from "./AccountOrderDetail";
import AccountDownloads from "./AccountDownloads";
import AgentLinks from "./AgentLinks";
const pages: AccountPage[] = [
  "overview",
  "orders",
  "addresses",
  "downloads",
  "profile",
  "security",
  "agents",
  "business",
  "partner",
];
const pageIcons: Record<AccountPage, IconName> = {
  overview: "layers",
  orders: "box",
  addresses: "globe",
  downloads: "arrow",
  profile: "people",
  security: "lock",
  agents: "layers",
  business: "people",
  partner: "percent",
};
const CompanyPortal = import.meta.env.VEYNDO_WITHOUT_B2B
  ? null
  : lazy(() => import("./CompanyPortal"));
const PartnerPortal = import.meta.env.VEYNDO_WITHOUT_B2B
  ? null
  : lazy(() => import("./PartnerPortal"));
export default function CustomerAccount({
  initialPage = "overview",
  cart,
  onCart,
  onClose,
}: {
  initialPage?: AccountPage;
  cart?: Cart;
  onCart: (cart: Cart) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null),
    content = useRef<HTMLDivElement>(null);
  const { a } = useAccountText(),
    { c } = useCustomerText();
  const b = useB2BText();
  const account = useCustomerAccount(cart, onCart);
  const [requestedPage, setPage] = useState<AccountPage>(initialPage),
    [orderId, setOrderId] = useState<string>();
  const purchasing =
    !!CompanyPortal &&
    !!account.options &&
    !account.options.disabledModules?.includes("b2b");
  const companies = useCompanies(account.profile?.id ?? "", purchasing);
  const partners = partnerCompanies(companies);
  /** The portals somebody has: purchasing for companies, payouts for the employees of a partner. */
  const has = (next: AccountPage) =>
    next === "business"
      ? purchasing
      : next !== "partner" || partners.length > 0;
  const page = has(requestedPage) ? requestedPage : "overview";
  const label = (next: AccountPage) =>
    next === "business"
      ? b("portal")
      : next === "partner"
        ? b("partnerPortal")
        : a(next);
  useEffect(() => {
    const node = dialog.current;
    const previous = document.activeElement;
    node?.showModal();
    const overflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      node?.close();
      document.body.style.overflow = overflow;
      if (previous instanceof HTMLElement) previous.focus();
    };
  }, []);
  const place = `${page}/${orderId ?? ""}`;
  const shown = useRef(place);
  useEffect(() => {
    content.current?.scrollTo?.({ top: 0 });
    // On a phone the pages list scrolls with the content; a page that was chosen starts at the top of the screen.
    if (shown.current !== place)
      content.current?.scrollIntoView?.({ block: "start" });
    shown.current = place;
  }, [place, account.signed]);
  const navigate = (next: AccountPage) => {
    setOrderId(undefined);
    setPage(next);
  };
  const onOrder = (id: string) => {
    setPage("orders");
    setOrderId(id);
  };
  const name =
    account.profile?.profile.firstName ||
    account.profile?.profile.name ||
    account.profile?.email;
  return (
    <dialog
      ref={dialog}
      className={`customer-account ${account.signed ? "is-signed" : "is-auth"}`}
      aria-labelledby="account-title"
      onCancel={onClose}
      onClick={(e) => {
        if (e.target === dialog.current) onClose();
      }}
    >
      <header className="account-header">
        <div>
          <small>{a("welcome")}</small>
          <h1 id="account-title">{a("title")}</h1>
        </div>
        <button
          className="account-close"
          onClick={onClose}
          aria-label={a("close")}
        >
          <Icon name="close" />
        </button>
      </header>
      <div className="account-workspace">
        {account.signed && (
          <aside className="account-sidebar">
            <div className="account-person">
              <span className="account-avatar" aria-hidden="true">
                {name?.slice(0, 1).toUpperCase() ?? "◇"}
              </span>
              <strong>{name}</strong>
              <small>{account.profile?.email}</small>
              <small>
                {c("customerNumber")}: {account.profile?.customerNumber}
              </small>
            </div>
            <nav aria-label={a("title")}>
              {pages.filter(has).map((next) => (
                <button
                  key={next}
                  aria-current={page === next ? "page" : undefined}
                  disabled={account.busy}
                  onClick={() => navigate(next)}
                >
                  <Icon name={pageIcons[next]} size={18} />
                  <span>{label(next)}</span>
                  <span aria-hidden="true">{page === next ? "•" : "↗"}</span>
                </button>
              ))}
            </nav>
            <button
              className="account-logout"
              disabled={account.busy}
              onClick={() => void account.logout()}
            >
              {a("logout")}
            </button>
          </aside>
        )}
        <div className="account-content" ref={content}>
          {account.error && (
            <p className="account-feedback is-error" role="alert">
              {account.error}
            </p>
          )}
          {account.feedback && (
            <p className="account-feedback" role="status">
              {account.feedback}
            </p>
          )}
          {!account.signed ? (
            <CustomerSignIn
              cart={cart}
              onCart={onCart}
              setSigned={account.setSigned}
              run={account.run}
              busy={account.busy}
            />
          ) : (
            <>
              {page !== "overview" && !orderId && (
                <div className="account-section-toolbar">
                  <h2>{label(page)}</h2>
                  <button
                    className="shop-secondary"
                    disabled={account.busy || account.loading}
                    onClick={() => void account.run(account.load)}
                  >
                    {a("refresh")}
                  </button>
                </div>
              )}
              {!account.profile && !account.loading && (
                <button
                  className="shop-secondary"
                  disabled={account.busy}
                  onClick={() => void account.run(account.load)}
                >
                  {a("refresh")}
                </button>
              )}
              {account.loading && !account.profile ? (
                <div className="account-loading" role="status">
                  <span className="account-spinner" />
                  {a("loading")}
                </div>
              ) : (
                account.profile && (
                  <>
                    {PartnerPortal && page === "partner" && (
                      <Suspense
                        fallback={<div role="status" aria-busy="true" />}
                      >
                        <PartnerPortal
                          companies={partners}
                          mainLocale={companies?.mainLocale ?? ""}
                        />
                      </Suspense>
                    )}
                    {CompanyPortal && page === "business" && (
                      <Suspense
                        fallback={<div role="status" aria-busy="true" />}
                      >
                        <CompanyPortal
                          onAdded={onClose}
                          cart={cart}
                          onCart={onCart}
                          customerId={account.profile.id}
                          busy={account.busy}
                          run={account.run}
                        />
                      </Suspense>
                    )}
                    {page === "overview" && (
                      <AccountCommerce
                        onOrder={onOrder}
                        onAdded={onClose}
                        overview={
                          <>
                            <AccountOverview
                              profile={account.profile}
                              orders={account.orders}
                              downloads={account.downloads.length}
                              onPage={navigate}
                              onOrder={onOrder}
                              onShop={onClose}
                            />
                            <CustomerSubscriptions
                              customerId={account.profile.id}
                            />
                            <SavedPaymentMethods
                              customerId={account.profile.id}
                            />
                          </>
                        }
                      />
                    )}
                    {page === "profile" && (
                      <>
                        <AccountProfile
                          profile={account.profile}
                          setProfile={account.setProfile}
                          options={account.options}
                          busy={account.busy}
                          run={account.run}
                          reload={account.load}
                        />
                        <ShoppingPreferences token={cart?.token} />
                      </>
                    )}
                    {page === "security" && (
                      <AccountSecurity busy={account.busy} run={account.run} />
                    )}
                    {page === "agents" && (
                      <AgentLinks
                        customerId={account.profile.id}
                        currency={cart?.price.currency ?? "EUR"}
                      />
                    )}
                    {page === "addresses" && (
                      <>
                        <p className="account-muted">{a("addressesHint")}</p>
                        <AddressBook
                          request={account.request}
                          path="/store-api/account/addresses"
                          countries={account.options?.countries ?? []}
                          onChange={() =>
                            void account.load().catch(account.failure)
                          }
                        />
                      </>
                    )}
                    {page === "orders" &&
                      (orderId ? (
                        <AccountOrderDetail
                          key={orderId}
                          id={orderId}
                          onBack={() => setOrderId(undefined)}
                          onOrder={onOrder}
                          downloads={account.downloads}
                          download={account.download}
                          busy={account.busy}
                          run={account.run}
                          onError={account.failure}
                          reload={account.load}
                        />
                      ) : (
                        <>
                          <AccountOrderList
                            orders={account.orders}
                            onSelect={onOrder}
                            onShop={onClose}
                          />
                          {account.nextCursor && (
                            <button
                              className="shop-secondary"
                              disabled={account.busy}
                              onClick={() => void account.moreOrders()}
                            >
                              {a("moreOrders")}
                            </button>
                          )}
                        </>
                      ))}
                    {page === "downloads" && (
                      <AccountDownloads
                        downloads={account.downloads}
                        busy={account.busy}
                        download={account.download}
                        onOrder={onOrder}
                      />
                    )}
                  </>
                )
              )}
              {page === "overview" && (
                <AppSurfaceSlot location="account.overview" />
              )}
            </>
          )}
        </div>
      </div>
    </dialog>
  );
}
