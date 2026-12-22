/** Select independent lazy applications; send sign-in surfaces to the Studio origin; contain failed imports and reset boundaries on navigation. */
import { lazy, Suspense, useEffect, useState } from "react";
import { useLocale } from "../shared/i18n/i18n";
import WorkspaceBoundary from "../shared/ui/WorkspaceBoundary";
import "../kit/tokens";
import {
  shopScope,
  storefrontURL,
  canonicalShopURL,
  hostnameShop,
} from "../shared/api/shop-scope";
import { hostEntry } from "../shared/api/installation";
import { studioAddress, useStudioOrigin } from "../shared/api/studio-origin";
const AdminHub = lazy(() => import("../platform/AdminHub"));
const Merchant = lazy(() => import("../admin/shell/Merchant"));
const PasswordRecovery = lazy(() => import("../admin/shell/PasswordRecovery"));
const Storefront = lazy(() => import("../storefront/shell/Storefront"));
const PlatformConsole = lazy(() => import("../platform/PlatformConsole"));
const ReviewPage = lazy(
  () => import("../../../components/apps/ui/admin/developer/ReviewPage"),
);
/** An app view is measured in the look of the shell that shows it. */
const reviewFrames = {
  admin: lazy(() => import("../admin/shell/AppReviewFrame")),
  shop: lazy(() => import("../storefront/shell/AppReviewFrame")),
};
/** The browser runner of the interface review opens one view of a build on its own. */
const review = location.hash === "#app-review";
/** The surface the address names: its fragment first, then what this host shows by itself. */
function addressed() {
  const { hash, hostname, search } = location;
  if (["#merchant", "#studio-content", "#login"].includes(hash))
    return "studio";
  if (hash === "#platform") return "console";
  if (hash === "#recover" || hash.startsWith("#recover/")) return "recovery";
  const entry = hash ? "shop" : hostEntry(hostname);
  return entry === "console" && search ? "shop" : entry;
}
export default function ApplicationRouter() {
  const { t } = useLocale();
  const canonical = canonicalShopURL(new URL(location.href));
  useEffect(() => {
    if (canonical) location.replace(canonical);
  }, [canonical]);
  const [surface, setSurface] = useState(addressed);
  const hub = surface === "directory",
    platform = surface === "console",
    admin = surface === "studio";
  useEffect(() => {
    const change = () => {
      setSurface(addressed());
      window.scrollTo({ top: 0, behavior: "instant" });
    };
    window.addEventListener("hashchange", change);
    return () => window.removeEventListener("hashchange", change);
  }, []);
  // Sign-in works only on the configured Studio origin. On another host (the service
  // directory) the operator console and Studio would fail as "no access": go there instead.
  const signIn = platform || admin || surface === "recovery";
  const studio = useStudioOrigin(!canonical && signIn);
  const moving = !!studio && signIn;
  useEffect(() => {
    if (moving && studio)
      location.replace(studioAddress(studio, hostnameShop()));
  }, [moving, studio]);
  if (canonical || moving) return <div role="status">…</div>;
  const content = review ? (
    <ReviewPage frames={reviewFrames} />
  ) : hub ? (
    <AdminHub />
  ) : surface === "recovery" ? (
    <PasswordRecovery />
  ) : platform ? (
    <PlatformConsole />
  ) : admin ? (
    <Merchant
      onExit={() => {
        location.assign(storefrontURL(shopScope()));
      }}
      onChanged={async () => {}}
    />
  ) : (
    <Storefront
      onMerchant={() => {
        location.assign(storefrontURL(shopScope(), true));
      }}
    />
  );
  return (
    <WorkspaceBoundary
      key={surface}
      title={t("failure")}
      retryLabel={t("refresh")}
      onRetry={() => window.location.reload()}
    >
      <Suspense fallback={<div role="status">…</div>}>{content}</Suspense>
    </WorkspaceBoundary>
  );
}
