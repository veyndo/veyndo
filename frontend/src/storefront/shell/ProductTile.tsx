/** Storefront adapter of the kit product card: maps a shop product to the part contract, keeps native URLs and texts. */
import { mediaImage } from "../../shared/media/product-media";
import {
  offerURL,
  productURL,
} from "../../../../components/catalog/ui/storefront/catalog/product-url";
import { useSoldInOffer } from "../../shared/commerce/offer-session";
import { useShopText } from "../../shared/i18n/shop-i18n";
import type { Product } from "../../shared/api/shop-api";
import { productCard, storefrontText } from "../../kit/storefront";
export type TileProduct = Pick<Product, "id" | "name" | "price" | "media"> &
  Partial<
    Pick<
      Product,
      | "description"
      | "stock"
      | "category"
      | "calculated_price"
      | "withoutDelivery"
      | "extra"
    >
  >;
const Card = productCard.Component;
export default function ProductTile({
  product: p,
  currency,
  locale,
  business = false,
  onViewed,
}: {
  product: TileProduct;
  /** Display currency of the price; defaults to the shop's current currency. */
  currency?: string;
  /** Display language; defaults to the shop's current language. */
  locale?: string;
  business?: boolean;
  onViewed?: () => void;
}) {
  const shop = useShopText();
  const category = p.category ? shop.s(p.category) : undefined;
  const language = locale ?? shop.locale;
  const sold = useSoldInOffer()(p.id);
  const priced = sold?.travels === false ? { ...p, ...p.withoutDelivery } : p;
  return (
    <div className="shop-tile" data-vy-reveal onMouseEnter={onViewed}>
      <Card
        locale={language}
        action={
          sold?.model
            ? storefrontText(language)(sold.timed ? "chooseTime" : "openOffer")
            : undefined
        }
        priceKind={business ? "net" : "gross"}
        product={{
          id: p.id,
          name: p.name,
          url: sold?.model ? offerURL(sold.model) : productURL(p),
          image: mediaImage(p.media) || undefined,
          description: p.description || undefined,
          category: category || undefined,
          price: priced.calculated_price?.unitPrice ?? priced.price,
          currency: currency ?? shop.currency,
          // How many of it are free is a question of the time.
          stock: sold ? undefined : (p.stock ?? 0),
        }}
      />
    </div>
  );
}
