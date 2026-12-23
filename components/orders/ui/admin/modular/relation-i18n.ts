/** Four-language vocabulary for the relations between the parts of a business model and what this shop does with each of them. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = readonly [string, string, string, string];
const words = {
  heading: [
    "How the parts follow each other",
    "Wie die Teile aufeinander folgen",
    "Comment les parties se suivent",
    "Cómo se siguen las partes",
  ],
  carriedOut: [
    "Carried out by this shop",
    "Wird in diesem Shop ausgeführt",
    "Appliqué par cette boutique",
    "Esta tienda lo aplica",
  ],
  notCarriedOut: [
    "Not carried out yet, so a model with it cannot be published",
    "Wird noch nicht ausgeführt, ein Modell damit lässt sich nicht veröffentlichen",
    "Pas encore appliqué : un modèle qui l’utilise ne peut pas être publié",
    "Todavía no se aplica, así que un modelo con ella no se puede publicar",
  ],
  refused: [
    "A model cannot be published with these relations",
    "Mit diesen Beziehungen lässt sich kein Modell veröffentlichen",
    "Aucun modèle ne peut être publié avec ces relations",
    "No se puede publicar un modelo con estas relaciones",
  ],
  kinds: [
    "Which relations this shop carries out",
    "Welche Beziehungen dieser Shop ausführt",
    "Quelles relations cette boutique applique",
    "Qué relaciones aplica esta tienda",
  ],
  unread: [
    "This shop did not say which relations it carries out.",
    "Dieser Shop hat nicht mitgeteilt, welche Beziehungen er ausführt.",
    "Cette boutique n’a pas indiqué quelles relations elle applique.",
    "Esta tienda no ha indicado qué relaciones aplica.",
  ],
  depends_on: [
    "{to} starts after {from}",
    "{to} beginnt nach {from}",
    "{to} commence après {from}",
    "{to} empieza después de {from}",
  ],
  parallel: [
    "{from} and {to} do not wait for each other",
    "{from} und {to} warten nicht aufeinander",
    "{from} et {to} ne s’attendent pas",
    "{from} y {to} no se esperan entre sí",
  ],
  alternative: [
    "Either {from} or {to}",
    "Entweder {from} oder {to}",
    "Soit {from}, soit {to}",
    "O bien {from} o bien {to}",
  ],
  conditional: [
    "{to} joins {from} only under a condition",
    "{to} kommt nur unter einer Bedingung zu {from} hinzu",
    "{to} s’ajoute à {from} seulement sous condition",
    "{to} se suma a {from} solo si se cumple una condición",
  ],
  shared_resource: [
    "{from} and {to} use the same resource",
    "{from} und {to} nutzen dieselbe Ressource",
    "{from} et {to} utilisent la même ressource",
    "{from} y {to} usan el mismo recurso",
  ],
  shared_settlement: [
    "{from} and {to} are billed together",
    "{from} und {to} werden gemeinsam abgerechnet",
    "{from} et {to} sont facturés ensemble",
    "{from} y {to} se facturan juntos",
  ],
  compensates_with: [
    "A rule says what becomes of {to} when {from} is cancelled",
    "Eine Regel sagt, was aus {to} wird, wenn {from} storniert wird",
    "Une règle dit ce que devient {to} si {from} est annulé",
    "Una regla indica qué pasa con {to} si se cancela {from}",
  ],
  temporal_coupling: [
    "{to} starts a set time before or after {from}",
    "{to} beginnt in einem festen zeitlichen Abstand zu {from}",
    "{to} commence à un intervalle fixe de {from}",
    "{to} empieza con un intervalo fijo respecto a {from}",
  ],
} satisfies Record<string, Words>;

/** The two parts of a relation that is only named, not chosen. */
export const ANY_PARTS = { from: "A", to: "B" };

export function useRelationText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return {
    t: (key: keyof typeof words) => words[key][index],
    /** A relation in plain words; a kind this release does not know stays readable as sent. */
    sentence: (kind: string, parts: { from: string; to: string }) =>
      kind in words
        ? words[kind as keyof typeof words][index]
            .replace("{from}", () => parts.from)
            .replace("{to}", () => parts.to)
        : `${kind}: ${parts.from}, ${parts.to}`,
  };
}
