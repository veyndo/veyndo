/** Render a published channel template around the storefront's original commerce controls. */
import { useContext, type ReactNode } from "react";
import { useAppRegistry } from "../../../../frontend/src/shared/apps/AppSurfaces";
import type { SurfacePart } from "../../../../frontend/src/shared/commerce/surfaces";
import { StorefrontContext } from "../../../../frontend/src/storefront/shell/StorefrontContext";
import { productURL } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import type { CommerceLayout as Kind } from "../commerce-layout";
import { usePublishedSite } from "./PublishedSite";
import SurfaceLayout from "./SurfaceLayout";

export default function CommerceLayout({
  kind,
  sections,
  parts,
}: {
  kind: Kind;
  sections: Record<string, ReactNode>;
  parts?: SurfacePart[];
}) {
  const { pages } = usePublishedSite();
  const { request, mainLocale } = useAppRegistry();
  const shop = useContext(StorefrontContext);
  return (
    <SurfaceLayout
      kind={kind}
      sections={sections}
      parts={parts}
      host={
        shop
          ? {
              pages,
              channel: shop.salesChannel,
              products: shop.products,
              request,
              mainLocale,
              onProduct: (id) => {
                const product = shop.products.find((p) => p.id === id);
                if (product) location.href = productURL(product);
              },
              onAdd: (id, quantity = 1) => void shop.add(id, quantity),
            }
          : undefined
      }
    />
  );
}
