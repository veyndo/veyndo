/** Words for an offer that is ordered on its own: the second cart that takes it, and the cart that waits meanwhile. */
import { getLocale } from "../../shared/i18n/i18n";

export const separateOrderWords = {
  title: [
    "This needs an order of its own",
    "Das braucht eine eigene Bestellung",
    "Il faut une commande à part",
    "Esto necesita un pedido aparte",
  ],
  why: [
    "An offer made of several parts is ordered on its own, so it cannot share a cart with other items. Your cart stays as it is.",
    "Ein Angebot aus mehreren Teilen wird einzeln bestellt und passt deshalb nicht mit anderen Artikeln in einen Warenkorb. Dein Warenkorb bleibt, wie er ist.",
    "Une offre composée de plusieurs parties se commande seule et ne peut donc pas partager un panier avec d’autres articles. Votre panier reste tel quel.",
    "Una oferta con varias partes se pide sola, por eso no puede compartir carrito con otros artículos. Tu carrito se queda como está.",
  ],
  how: [
    "Start a second order for it. You can return to your cart at any time and order both one after the other.",
    "Beginne dafür eine zweite Bestellung. Du kannst jederzeit zu deinem Warenkorb zurückkehren und beides nacheinander bestellen.",
    "Commencez une deuxième commande. Vous pouvez revenir à votre panier à tout moment et passer les deux commandes l’une après l’autre.",
    "Empieza un segundo pedido. Puedes volver a tu carrito en cualquier momento y hacer los dos pedidos uno tras otro.",
  ],
  start: [
    "Start a second order",
    "Zweite Bestellung beginnen",
    "Commencer une deuxième commande",
    "Empezar un segundo pedido",
  ],
  keep: [
    "Do not add it",
    "Nicht hinzufügen",
    "Ne pas l’ajouter",
    "No añadirlo",
  ],
  waiting: [
    "You have another cart: {items} · {total}",
    "Du hast noch einen Warenkorb: {items} · {total}",
    "Vous avez un autre panier : {items} · {total}",
    "Tienes otro carrito: {items} · {total}",
  ],
  oneItem: ["1 item", "1 Artikel", "1 article", "1 artículo"],
  items: [
    "{count} items",
    "{count} Artikel",
    "{count} articles",
    "{count} artículos",
  ],
  open: [
    "Continue with this cart",
    "Mit diesem Warenkorb weitermachen",
    "Continuer avec ce panier",
    "Seguir con este carrito",
  ],
} as const;

export function separateOrderText(
  key: keyof typeof separateOrderWords,
  params: Record<string, string | number> = {},
) {
  const text: string =
    separateOrderWords[key][
      { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[getLocale()]
    ];
  return text.replace(/\{(\w+)\}/g, (all, name) => String(params[name] ?? all));
}
