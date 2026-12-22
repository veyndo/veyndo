/** The storefront look around one app view, without header, cart or shop data; the interface review measures the view in it. */
import type { ReactNode } from "react";
import "../../shared/styles/apps.css";
import "../../shared/styles/workbench.css";
import "../styles/shop.css";
import "../styles/storefront-polish.css";
import "../styles/experience-polish.css";
export default function AppReviewFrame({ children }: { children: ReactNode }) {
  return (
    <div className="shop">
      <main className="shop-content">{children}</main>
    </div>
  );
}
